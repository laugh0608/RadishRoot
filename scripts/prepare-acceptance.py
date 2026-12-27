#!/usr/bin/env python3
"""从一次本地打包的读回材料生成内部复验清单和空白报告。不会构建、安装或启动。"""
import argparse
import hashlib
import json
from pathlib import Path
import re
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[1]
# 从 Git 独立枚举构建输入，绝不把包内的文本当作待打开的路径。
BUILD = ('.cargo/config.toml', 'Cargo.toml', 'Cargo.lock', 'rust-toolchain.toml',
         'kernel', 'host-runner', 'xtask', 'tools/boot')
PAYLOAD = ('system.img', 'manifest.json', 'sources.sha256')
HEX = re.compile('[0-9a-f]{64}')


def require(condition, message):
    if not condition:
        raise ValueError(message)


def regular(path, limit):
    require(path.resolve(strict=True) == path and path.is_file(), f'需要普通文件 {path}')
    size = path.stat().st_size
    require(0 < size <= limit, f'文件尺寸异常 {path}')
    return path


def digest(path, limit=2 ** 21):
    h = hashlib.sha256()
    with regular(path, limit).open('rb') as f:
        for block in iter(lambda: f.read(1024 * 1024), b''):
            h.update(block)
    return h.hexdigest()


def git(root, *args):
    return subprocess.run(['git', *args], cwd=root, check=True, stdout=subprocess.PIPE,
                          timeout=30).stdout.decode('utf-8')


def package_dir(root, arg):
    path = root / arg
    require(path.name == 'package' and path.parent.parent == root / 'target'
            and re.fullmatch(r'xtask-[0-9]+-[0-9]+-[0-9]+', path.parent.name)
            and path.resolve(strict=True) == path, '需要本仓库 target/xtask-*/package')
    require({p.name for p in path.iterdir()} == {*PAYLOAD, 'SHA256SUMS'},
            '交接需要未增删文件的四文件包')
    return path


def verify_files(package, anchor, size):
    checks = regular(package / 'SHA256SUMS', 1024).read_bytes()
    require(hashlib.sha256(checks).hexdigest() == anchor, 'SHA256SUMS 与独立记录不符')
    hashes = {name: digest(package / name, size if name == 'system.img' else 2 ** 21)
              for name in PAYLOAD}
    require((package / 'system.img').stat().st_size == size, '镜像容量不符')
    expected = ''.join(f'{hashes[name]}  {name}\n' for name in PAYLOAD)
    require(checks == expected.encode(), '包内文件摘要或路径不符')
    return hashes


def verify_source(root, package, source):
    commit = git(root, 'rev-parse', '--verify', 'HEAD').strip()
    require(source == {'commit': commit, 'dirty': False, 'checksums': 'sources.sha256'}
            and source['dirty'] is False, '需要当前 HEAD 的干净构建')
    require(not git(root, 'status', '--porcelain=v1', '-uall', '--',
                    *BUILD, 'tools/host/licenses', 'LICENSE'), '构建输入或许可材料有本地差异')
    names = git(root, 'ls-tree', '-r', '-z', '--name-only', commit, '--', *BUILD)
    files = sorted(names.removesuffix('\0').split('\0'))
    require(0 < len(files) <= 1024, '构建输入数量异常')
    expected = ''.join(f'{digest(root / name, 10 * 1024 * 1024)}  {name}\n' for name in files)
    require((package / 'sources.sha256').read_bytes() == expected.encode(), '构建输入清单不符')
    return commit, len(files)


def check_manifest(data, locks, workspace, channel, image_hash):
    require(data['schema_version'] == 1 and data['version'] == workspace['package']['version']
            and data['boot_test'] == 'passed', '需要当前版本的 v1 启动验收包')
    image = data['image']
    require(image['file'] == 'system.img' and image['bytes'] == int(locks['disk_bytes'])
            and image['sha256'] == image_hash, '清单内镜像身份不符')
    build = data['build']
    require(build['profile'] == 'release' and build['target'] == 'x86_64-unknown-none'
            and build['toolchain'].startswith(channel + '-')
            and re.fullmatch(r'[0-9a-f]{40}', build['rustc_commit'])
            and build['efi_sha256'] == locks['limine_efi_sha256']
            and all(build[k] == locks[k] for k in ('limine_version', 'debian_image')),
            '构建工具或引导材料不符')
    for key in ('qemu_version', 'machine', 'firmware_code_sha256', 'firmware_vars_sha256',
                'cpus', 'memory_mib'):
        expected = int(locks[key]) if key in ('cpus', 'memory_mib') else locks[key]
        require(data['boot_target'][key] == expected, f'启动配置不符 {key}')


def notices(root, packages, readback, locks):
    """逐件记录许可文本的归档位置。目录表示随盘或仅宿主，不推断最终链接组成。"""
    crates = {}
    supplements = {'embedded-graphics': 'fonts', 'unicode-ident': 'unicode', 'sdl2-sys': 'zlib'}
    for p in packages:
        if 'source' not in p:
            continue
        name = f"{p['name']}-{p['version']}"
        src = p['source']
        if src.startswith('git+'):
            require(re.search(r'#([0-9a-f]{40})$', src), f'缺少 Git 锁定版本 {name}')
        else:
            require(src.startswith('registry+') and HEX.fullmatch(p['checksum']),
                    f'缺少 registry 摘要 {name}')
        require(name not in crates, f'重复依赖身份 {name}')
        if src == 'registry+https://github.com/rust-lang/crates.io-index':
            src = f"https://crates.io/crates/{p['name']}/{p['version']}"
        crates[name] = (src, p.get('checksum', src.partition('#')[2]))
        if p['name'] in supplements:
            crates[name + '-' + supplements[p['name']]] = crates[name]

    listing = ['location\tfile\tsha256\tsource\tchecksum_or_commit']
    esp = {'LICENSE': locks['limine_license_sha256'], '3RDPARTY.md': locks['limine_notices_sha256']}
    for name, sha in esp.items():
        listing.append(f"ESP\t{name}\t{sha}\t{locks['limine_url']}\t{locks['limine_archive_sha256']}")
    for folder, location in [('boot', 'ESP'), ('host', 'host')]:
        for path in sorted((root / 'tools' / folder / 'licenses').iterdir()):
            require(path.suffix == '.txt', f'许可文件类型异常 {path.name}')
            require(path.stem in crates, f'许可重复或无对应依赖 {path.name}')
            source, revision = crates.pop(path.stem)
            sha = digest(path)
            if location == 'ESP':
                esp[path.name] = sha
            listing.append(f'{location}\t{path.name}\t{sha}\t{source}\t{revision}')
    require(not crates, f'缺少依赖许可 {sorted(crates)}')
    require(readback.resolve(strict=True) == readback
            and {f.name for f in readback.iterdir()} == esp.keys(), 'ESP 读回许可清单不符')
    for name, sha in esp.items():
        require(digest(readback / name) == sha, f'ESP 许可摘要不符 {name}')
    return '\n'.join(listing) + '\n'


def matrix(plan):
    rows = {}
    for line in plan.splitlines():
        if not line.startswith('| AT'):
            continue
        item, _, _, _, evidence = line.strip('|').strip().split(' | ')
        at, fr = item.split('<br>')
        require(at not in rows and re.fullmatch(r'FR\d\d( FR\d\d)*', fr) and evidence,
                f'重复或不完整的验收项 {at}')
        rows[at] = f'| {at} | {fr} | {evidence} | | | | |'
    require(set(rows) == {f'AT{i:02}' for i in range(1, 25)}, '验收矩阵缺项或有未知编号')
    return '\n'.join(rows[key] for key in sorted(rows))


def verify_steps(run, hashes):
    steps = regular(run / 'steps.txt', 2 ** 21).read_text(encoding='utf-8').splitlines()
    for name, sha in hashes.items():
        require(f"{sha}  {run / 'package.partial' / name}" in steps, f'打包记录未对应 {name}')
    require('package_boot=pass single_disk=readonly fresh_vars=true workbench=ready entries=0' in steps
            and steps[-2:] == ['package_checksums=pass system.img manifest.json sources.sha256',
                              'result=success (scope recorded by action)'], '缺少启动及打包成功记录')


def prepare(root, arg, anchor):
    import tomllib

    package = package_dir(root, arg)
    run = package.parent
    tsv = (root / 'tools/boot/manifest.tsv').read_text(encoding='utf-8')
    locks = {}
    for line in tsv.splitlines():
        if line and not line.startswith('#'):
            key, value = line.split('\t')
            require(key not in locks, f'重复的引导配置 {key}')
            locks[key] = value
    hashes = verify_files(package, anchor, int(locks['disk_bytes']))
    data = json.loads((package / 'manifest.json').read_bytes())
    commit, count = verify_source(root, package, data['source'])

    def toml(name):
        return tomllib.loads((root / name).read_text(encoding='utf-8'))

    check_manifest(data, locks, toml('Cargo.toml')['workspace'],
                   toml('rust-toolchain.toml')['toolchain']['channel'], hashes['system.img'])
    build = data['build']
    stages = list(run.glob('image-*'))
    require(len(stages) == 1, '需要同一次制盘的唯一输出')
    output = stages[0] / 'output'
    require(digest(output / 'kernel-readback.elf', 64 * 1024 * 1024) == build['kernel_sha256']
            and digest(output / 'boot-readback.efi') == locks['limine_efi_sha256'],
            '内核或 EFI 读回不符')
    license_list = notices(root, toml('Cargo.lock')['package'], output / 'licenses-readback', locks)
    verify_steps(run, hashes)
    plan = regular(root / 'docs/mvp-plan.md', 2 ** 21).read_bytes()
    report = f"""# RadishRoot 内部候选验收报告

此表仅登记交接输入。空白项尚无验收结论。每项按 docs/mvp-plan.md 第 16–17 节填写，保留失败与复跑记录。

## 候选身份

- Git {commit}，版本 {data['version']}，构建输入 {count} 份。
- 包目录 {package.relative_to(root)}，打包记录 {run.relative_to(root)}/steps.txt。
- SHA256SUMS 的 SHA-256 为 {anchor}。
- system.img 的 SHA-256 为 {hashes['system.img']}。
- 内核 SHA-256 为 {build['kernel_sha256']}。
- 工具链 {build['toolchain']}，rustc {build['rustc_commit']}，目标 {build['target']}。
- 引导与环境基线见 tools/boot/manifest.tsv，依赖与声明见 third-party.tsv。
- 原创 LICENSE 的 SHA-256 为 {digest(root / 'LICENSE')}。
- third-party.tsv 的 SHA-256 为 {hashlib.sha256(license_list.encode()).hexdigest()}。
- 本次矩阵来源 docs/mvp-plan.md 的 SHA-256 为 {hashlib.sha256(plan).hexdigest()}。
- 实测宿主、工具/固件、安装源与目标、启动 ID、验收人和日期待填写。

## 独立复验

| 编号 | 需求 | 所需证据 | 实测命令、夹具与运行目录 | 日志、画面与独立读回 | 人工观察与偏差 | 结论 |
| --- | --- | --- | --- | --- | --- | --- |
{matrix(plan.decode('utf-8'))}

## 交付审查

- 安装后回归与 AT21 正常循环、隔离中断记录
- P0 / P1 阻断、P2 影响与处置
- 来源、许可、候选一致性及剩余风险
- MVP 范围与最终评审结论
"""
    directory = Path(tempfile.mkdtemp(prefix='acceptance-', dir=root / 'target'))
    for name, body in [('third-party.tsv', license_list), ('acceptance-report.md', report)]:
        with (directory / name).open('x', encoding='utf-8', newline='\n') as file:
            file.write(body)
    return directory


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--package', type=Path, required=True)
    parser.add_argument('--checksums-sha256', required=True, help='独立记录的 SHA256SUMS 文件摘要')
    args = parser.parse_args()
    if sys.version_info < (3, 11):
        parser.error('交接材料生成需要 Python 3.11+')
    if not HEX.fullmatch(args.checksums_sha256):
        parser.error('必须提供 64 位小写十六进制摘要')
    try:
        directory = prepare(ROOT, args.package, args.checksums_sha256)
    except (OSError, ValueError, KeyError, TypeError, AttributeError, RecursionError,
            subprocess.SubprocessError) as error:
        print(f'交接材料核对失败，未取得有效报告。{error}', file=sys.stderr)
        return 1
    print(f'acceptance={directory}')
    return 0


if __name__ == '__main__':
    sys.exit(main())
