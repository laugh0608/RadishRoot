"""交接材料测试只使用小文件和合成清单，不需要 QEMU、容器或缓存。"""
import hashlib
import importlib.util
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[2]
spec = importlib.util.spec_from_file_location('acceptance', ROOT / 'scripts/prepare-acceptance.py')
acceptance = importlib.util.module_from_spec(spec)
spec.loader.exec_module(acceptance)


def sha(data):
    return hashlib.sha256(data).hexdigest()


class AcceptanceMaterial(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name).resolve()
        self.run = self.root / 'target/xtask-1-2-3'
        self.package = self.run / 'package'
        self.package.mkdir(parents=True)
        checks = ''
        for name in ('system.img', 'manifest.json', 'sources.sha256'):
            content = name.encode()
            (self.package / name).write_bytes(content)
            checks += f'{sha(content)}  {name}\n'
        self.sums = self.package / 'SHA256SUMS'
        self.sums.write_bytes(checks.encode())
        self.anchor = sha(checks.encode())

    def test_identity_covers_checksums_paths_and_actual_bytes(self):
        def check(anchor):
            return acceptance.verify_files(self.package, anchor, 10)

        self.assertEqual(check(self.anchor)['system.img'], sha(b'system.img'))
        with self.assertRaisesRegex(ValueError, '独立记录'):
            check('0' * 64)
        (self.package / 'system.img').write_bytes(b'other.img!')
        with self.assertRaisesRegex(ValueError, '包内文件'):
            check(self.anchor)
        (self.package / 'system.img').write_bytes(b'system.img')
        self.sums.write_bytes(self.sums.read_bytes().replace(b'system.img', b'../outside'))
        with self.assertRaisesRegex(ValueError, '包内文件'):
            check(sha(self.sums.read_bytes()))

    def test_package_excludes_extra_files_and_symlinks(self):
        self.assertEqual(acceptance.package_dir(self.root, self.package), self.package)
        (self.package / 'extra').touch()
        with self.assertRaisesRegex(ValueError, '四文件'):
            acceptance.package_dir(self.root, self.package)
        alias = self.run.parent / 'xtask-2-3-4'
        alias.symlink_to(self.run, target_is_directory=True)
        with self.assertRaisesRegex(ValueError, '本仓库'):
            acceptance.package_dir(self.root, alias / 'package')
        with self.assertRaisesRegex(ValueError, '普通文件'):
            acceptance.digest(alias / 'package/system.img')

    def test_source_matches_git_and_exact_file_set(self):
        source = {'commit': 'a' * 40, 'checksums': 'sources.sha256', 'dirty': False}
        (self.root / 'Cargo.lock').write_bytes(b'locked')
        text = sha(b'locked') + '  Cargo.lock\n'
        listing = self.package / 'sources.sha256'
        listing.write_bytes(text.encode())

        def check(dirty=''):
            with patch.object(acceptance, 'git', side_effect=['a' * 40, dirty, 'Cargo.lock\0']):
                return acceptance.verify_source(self.root, self.package, source)

        self.assertEqual(check(), ('a' * 40, 1))
        with self.assertRaisesRegex(ValueError, '本地差异'):
            check(' M Cargo.lock')
        listing.write_bytes((text * 2).encode())
        with self.assertRaisesRegex(ValueError, '清单不符'):
            check()
        for key, value in [('commit', 'b' * 40), ('dirty', True), ('dirty', 0)]:
            with patch.dict(source, {key: value}), self.assertRaisesRegex(ValueError, '干净构建'):
                check()

    def test_only_matching_successful_run_can_supply_boot_evidence(self):
        steps = self.run / 'steps.txt'
        content = (f"{self.anchor}  {self.run}/package.partial/system.img\n"
                   "package_boot=pass single_disk=readonly fresh_vars=true workbench=ready entries=0\n"
                   "package_checksums=pass system.img manifest.json sources.sha256\n"
                   "result=success (scope recorded by action)\n")
        for log in [content, content.replace('xtask-1-2-3', 'xtask-7-8-9'),
                    content.replace('pass single_disk', 'not_run single_disk'),
                    content + 'result=failure\n']:
            steps.write_text(log, encoding='utf-8')
            if log == content:
                acceptance.verify_steps(self.run, {'system.img': self.anchor})
            else:
                with self.assertRaises(ValueError):
                    acceptance.verify_steps(self.run, {'system.img': self.anchor})

    def test_notices_cover_supplements_host_packages_and_esp_bytes(self):
        esp = self.root / 'readback'
        boot = self.root / 'tools/boot/licenses'
        host = self.root / 'tools/host/licenses'
        for folder in [esp, boot, host]:
            folder.mkdir(parents=True)
        for name in ['LICENSE', '3RDPARTY.md', 'unicode-ident-1.txt', 'unicode-ident-1-unicode.txt']:
            (esp / name).write_bytes(b'notice')
            if name.endswith('.txt'):
                (boot / name).write_bytes(b'notice')
        (host / 'tool-2.txt').write_bytes(b'host')
        locks = {'limine_license_sha256': sha(b'notice'), 'limine_notices_sha256': sha(b'notice'),
                 'limine_archive_sha256': 'b' * 64, 'limine_url': 'https://example.invalid'}
        packages = [{'name': 'unicode-ident', 'version': '1', 'source': 'registry+test',
                     'checksum': 'c' * 64},
                    {'name': 'tool', 'version': '2', 'source': 'git+test#' + 'a' * 40}]

        def check():
            return acceptance.notices(self.root, packages, esp, locks)

        self.assertIn('host\ttool-2.txt', check())
        (esp / 'unicode-ident-1.txt').write_bytes(b'changed')
        with self.assertRaisesRegex(ValueError, '许可摘要不符'):
            check()
        (boot / 'unicode-ident-1-unicode.txt').unlink()
        with self.assertRaisesRegex(ValueError, '缺少依赖许可'):
            check()
        packages[1]['source'] = 'git+test#dev'
        with self.assertRaisesRegex(ValueError, 'Git 锁定'):
            check()

    def test_matrix_is_complete_and_does_not_prejudge_outcomes(self):
        plan = (ROOT / 'docs/mvp-plan.md').read_text(encoding='utf-8')
        rows = acceptance.matrix(plan).splitlines()
        self.assertEqual(len(rows), 24)
        self.assertTrue(all(row.endswith('| | | | |') for row in rows))
        self.assertTrue(rows[18].startswith('| AT19 | FR01 FR12 |'))
        self.assertIn('独立读盘', rows[18])
        for mutation in ['AT01', 'XX02', 'AT25']:
            with self.assertRaises(ValueError):
                acceptance.matrix(plan.replace('| AT02<br>', f'| {mutation}<br>'))
