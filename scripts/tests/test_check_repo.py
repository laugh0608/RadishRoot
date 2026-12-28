"""Negative cases use disposable copies and synthetic Git history only."""
import importlib.util
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile
import unittest
from urllib.parse import quote

SOURCE = Path(__file__).resolve().parents[2]
if str(SOURCE) not in sys.path:
    sys.path.insert(0, str(SOURCE))


def load_script(name):
    spec = importlib.util.spec_from_file_location(name, SOURCE / 'scripts' / (name + '.py'))
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


checker = load_script('check-repo')
sync = load_script('sync-architecture-map')


class PlanChecks(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.plan = sync.PLAN.read_text(encoding='utf-8')
        html = sync.MAP.read_text(encoding='utf-8')
        cls.nodes = json.loads(sync.script_block(html, 'architecture')[1])['nodes']

    def expect_failure(self, pattern, substitution, message):
        plan, count = re.subn(pattern, substitution, self.plan, count=1, flags=re.M)
        self.assertEqual(count, 1)
        with self.assertRaisesRegex(ValueError, message):
            sync.task_snapshot(plan, self.nodes)

    def test_task_ownership_and_target(self):
        self.expect_failure(r'\[T01\]\(', '[T02](', '重复归属')
        self.expect_failure(r'\[T02\]\(#[^)]+\)', '[T02](#capability-map)', 'T02 任务契约链接错绑')
        self.expect_failure(r'^### T32 [\s\S]+?(?=^## )', '', '任务正文须唯一覆盖')

    def test_contract_links_follow_task_and_domain(self):
        self.expect_failure(r'topics/kernel-devices\.md#t02\)', 'topics/kernel-devices.md#t03)', 'T02 通过条件')
        self.expect_failure(r'topics/kernel-devices\.md#t02\)', 'topics/storage-files.md#t02)', 'T02 通过条件')

    def test_prerequisites_form_a_dag(self):
        self.expect_failure('前置：无 ·', '前置：T02 ·', '前置任务成环')
        self.expect_failure('前置：无 ·', '前置：T33 ·', '前置任务未知')
        self.expect_failure('前置：T01 ·', '前置：T01、T01 ·', '前置任务未知或重复')

    def test_topic_rollups_follow_task_sections(self):
        self.expect_failure(r'(\[T02\]\([^)]+\) \| )M0', r'\1M1', '子专题阶段与任务不符')
        self.expect_failure(r'(\[T02\]\([^)]+\) \| M0 \| )AT01', r'\1AT02', '子专题验收关联与任务不符')
        self.expect_failure('验收关联：AT01–AT24', '验收关联：AT01–AT25', '编号未知')
        self.expect_failure('验收关联：AT01–AT24', '验收关联：AT24–AT01', '范围倒置')

    def test_mvp_scope_matrix_and_reverse_index(self):
        self.expect_failure(r'^\| FR01 \| [^|]+ \| [^|]+ \|$', '', '需求定义与覆盖索引')
        self.expect_failure(r'^\| AT01<br>FR01 ', '| AT01<br>FR02 ', '覆盖索引与验收矩阵不符')
        self.expect_failure(r'^\| AT01<br>FR01 ', '| AT01<br>FR01、', '需求列格式错误')
        self.expect_failure(r'^\| FR01 \| AT01、', '| FR01 | AT02、', '覆盖索引与验收矩阵不符')
        self.expect_failure(r'^\| AT01<br>', '| AT02<br>', '验收矩阵编号重复')
        self.expect_failure(r'^\| AT01<br>.*$', '', '验收矩阵须包含')

    def test_new_bidirectional_relation_is_allowed(self):
        plan = self.plan.replace('AT01<br>FR01 ', 'AT01<br>FR01 FR02 ')
        plan = plan.replace('| FR02 | AT02、', '| FR02 | AT01、AT02、')
        self.assertNotEqual(plan, self.plan)
        sync.task_snapshot(plan, self.nodes)


class RepositoryChecks(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory(prefix='radishroot-governance-test-')
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name) / 'repo'
        files, _, _ = checker.inventory(SOURCE)
        for name in files:
            source = SOURCE / name
            if source.is_file() and not source.is_symlink():
                target = self.root / name
                target.parent.mkdir(parents=True, exist_ok=True)
                shutil.copyfile(source, target)

    def errors(self, base=None):
        return checker.check_repository(self.root, base)[0]

    def mutate_json(self, path, change):
        p = self.root / path
        data = json.loads(p.read_text())
        change(data)
        p.write_text(json.dumps(data, ensure_ascii=False, indent=2) + '\n')

    def git(self, *args):
        env = dict(os.environ, GIT_CONFIG_NOSYSTEM='1', GIT_CONFIG_GLOBAL=os.devnull,
                   GIT_AUTHOR_NAME='Synthetic Test', GIT_AUTHOR_EMAIL='test@example.invalid',
                   GIT_COMMITTER_NAME='Synthetic Test', GIT_COMMITTER_EMAIL='test@example.invalid')
        result = subprocess.run(['git', '-C', str(self.root), *args], env=env,
                                capture_output=True, text=True)
        self.assertEqual(result.returncode, 0, result.stderr)
        return result.stdout.strip()

    def test_baseline_without_git(self):
        self.assertEqual(self.errors(), [])
        self.assertIn('files only', checker.check_repository(self.root)[1])

    def test_missing_required_file(self):
        (self.root / 'SECURITY.md').unlink()
        self.assertTrue(any('missing required file' in e for e in self.errors()))

    def test_docs_standards_and_frontmatter_rules(self):
        (self.root / 'docs/legacy-no-frontmatter.md').write_text('# Legacy\n\n---\n\nBody.\n')
        (self.root / 'docs/unclosed-frontmatter.md').write_text('---\nmaintenance: invalid\n')
        (self.root / 'docs/valid-frontmatter.md').write_text(
            '---\nmaintenance: living\nstatus: partial\nstatusNote: waiting on review\nauthority: reference\n---\n\n# Valid\n'
        )
        (self.root / 'non-docs-frontmatter.md').write_text('---\nmaintenance: invalid\n---\n\n# Ignored outside docs\n')
        self.assertEqual(self.errors(), [])

        invalid_cases = (
            ('---\nmaintenance: draft\n---\n\n# Bad\n', 'invalid frontmatter maintenance'),
            ('---\nstatus: pending\n---\n\n# Bad\n', 'invalid frontmatter status'),
            ('---\nstatus: partial\n---\n\n# Bad\n', 'requires a non-empty statusNote'),
            ('---\nstatus: blocked\nstatusNote: ""\n---\n\n# Bad\n', 'requires a non-empty statusNote'),
            ('---\nstatusNote: orphan note\n---\n\n# Bad\n', 'statusNote requires status'),
            ('---\nstatus: open\nstatusNote: ""\n---\n\n# Bad\n', 'statusNote must not be empty'),
            ('---\nauthority: official\n---\n\n# Bad\n', 'invalid frontmatter authority'),
        )
        for content, expected in invalid_cases:
            with self.subTest(expected=expected, content=content):
                (self.root / 'docs/bad-frontmatter.md').write_text(content)
                errors = self.errors()
                self.assertTrue(any(expected in e for e in errors), errors)

        (self.root / 'docs/bad-frontmatter.md').unlink()
        (self.root / 'docs/STANDARDS.md').unlink()
        self.assertIn('missing required file: docs/STANDARDS.md', self.errors())

    def test_root_entry_drift(self):
        with (self.root / 'CLAUDE.md').open('a') as f:
            f.write('\nDrift\n')
        self.assertIn('CLAUDE.md must match the @AGENTS.md pointer template', self.errors())

    def test_agents_entry_budget(self):
        self.assertEqual(checker.MAX_AGENTS_LINES, 300)
        self.assertEqual(checker.MAX_AGENTS_BYTES, 20480)
        (self.root / 'AGENTS.md').write_text('# Boundary\n' + 'line\n' * (checker.MAX_AGENTS_LINES - 1))
        self.assertEqual(self.errors(), [])
        (self.root / 'AGENTS.md').write_text('# Oversized\n' + 'line\n' * checker.MAX_AGENTS_LINES)
        self.assertIn(f'AGENTS.md exceeds {checker.MAX_AGENTS_LINES} line limit', self.errors())
        header = '# ByteBoundary\n'
        (self.root / 'AGENTS.md').write_text(header + 'a' * (checker.MAX_AGENTS_BYTES - len(header) - 1) + '\n')
        self.assertEqual(self.errors(), [])
        (self.root / 'AGENTS.md').write_text(header + 'a' * checker.MAX_AGENTS_BYTES + '\n')
        self.assertIn(f'AGENTS.md exceeds {checker.MAX_AGENTS_BYTES} byte limit', self.errors())

    def test_task_change_requires_fresh_architecture_map(self):
        plan = self.root / 'docs/mvp-plan.md'
        changed, count = re.subn(r'(^### T\d+ [^\n]+\n\n)- \[[ x]\] [^[]+',
                                 r'\1- [ ] 状态：暂停。合成测试状态。', plan.read_text(),
                                 count=1, flags=re.M)
        self.assertEqual(count, 1)
        plan.write_text(changed)
        self.assertTrue(any('任务快照与 MVP 规划不符' in error for error in self.errors()))
        subprocess.run([sys.executable, self.root / 'scripts/sync-architecture-map.py', '--write'],
                       check=True, capture_output=True)
        self.assertEqual(self.errors(), [])

    def test_contract_cannot_link_back_to_another_valid_task(self):
        page = self.root / 'docs/topics/kernel-devices.md'
        text = page.read_text()
        links = re.findall(r'\[任务、前置与证据\]\(([^)]+)\)', text)
        self.assertGreaterEqual(len(links), 2)
        page.write_text(text.replace(links[0], links[1], 1))
        self.assertTrue(any('专题契约回链错绑' in error for error in self.errors()))

    def test_asset_check_condition_cannot_skip_pull_requests(self):
        def change(workflow):
            workflow['jobs']['repo-hygiene']['steps'][1]['if'] = 'false'
        self.mutate_json('.github/workflows/pr-check.yml', change)
        self.assertIn('binary asset range or PR condition drift', self.errors())

    def test_layout_check_contract_drift(self):
        def change(workflow):
            workflow['jobs']['repo-hygiene']['steps'][3]['run'] = 'true'
        self.mutate_json('.github/workflows/pr-check.yml', change)
        self.assertIn('repository layout policy contract drift', self.errors())

    def test_untracked_text_and_links(self):
        (self.root / 'new.md').write_bytes(b'Bad \r\n[broken](missing.md)\r\n')
        errors = self.errors()
        for expected in ('BOM/CR', 'trailing whitespace', 'missing link'):
            self.assertTrue(any(expected in e for e in errors), errors)

    def test_reference_links_and_escape(self):
        (self.root / 'new.md').write_text('[ref]: absent.md\n[escape](../../outside.md)\n')
        errors = self.errors()
        self.assertTrue(any('missing link' in e for e in errors))
        self.assertTrue(any('leaves repository' in e for e in errors))

    def test_markdown_fragments_include_same_page_and_reference_links(self):
        peer = self.root / 'two words.md'
        peer.write_text('## AT 摘要 / 标题\n## AT 摘要 / 标题\n<a id="manual"></a>\n'
                        '   ~~~~md\n## 假标题\n   ~~~\n<a id="fake"></a>\n~~~~~\n')
        page = self.root / 'test-anchors.md'
        page.write_text('## 自身\n[self](#自身) [peer](two%20words.md#at-摘要--标题-1)\n'
                        '[a]: <two words.md#manual>\n[escaped](two%20words.md#' + quote('at-摘要--标题') + ')\n'
                        '`[code](#missing)` [external](https://example.invalid/#missing)\n'
                        '```md\n[ignored](missing.md#ignored)\n```\n')
        self.assertEqual(self.errors(), [])
        with page.open('a') as out:
            out.write('[local](#missing)\n[test]: two%20words.md#假标题\n'
                      '[missing](two%20words.md#fake)\n')
        errors = self.errors()
        for target in ('#missing', 'two%20words.md#假标题', 'two%20words.md#fake'):
            self.assertIn(f'test-anchors.md: missing Markdown anchor: {target}', errors)

    def test_ignored_outputs_and_symlinks(self):
        (self.root / '.env').write_bytes(b'private local content\xff')
        (self.root / 'runtime').mkdir()
        (self.root / 'runtime/disk.img').write_bytes(b'not a product image')
        self.assertEqual(self.errors(), [])
        (self.root / 'external.md').symlink_to('/nonexistent-radishroot-test')
        self.assertTrue(any('symlinks' in e for e in self.errors()))

    def test_ruleset_scope_and_bypass(self):
        def change(data):
            data['conditions']['ref_name']['include'] = ['~ALL']
            data['bypass_actors'][0]['bypass_mode'] = 'always'
        self.mutate_json('.github/rulesets/master-protection.json', change)
        errors = self.errors()
        self.assertIn('ruleset branch scope drift', errors)
        self.assertIn('ruleset bypass drift', errors)

    def test_format_size_and_ignore_policy(self):
        (self.root / 'invalid.json').write_text('{bad json}\n')
        (self.root / 'large.png').write_bytes(b'0' * (10 * 1024 * 1024 + 1))
        with (self.root / '.gitignore').open('a') as f:
            f.write('Cargo.lock\n')
        errors = self.errors()
        for expected in ('expected JSON', 'size limit', 'source/lockfile incorrectly ignored'):
            self.assertTrue(any(expected in e for e in errors), errors)

    def test_workflow_failure_bypass(self):
        def change(data):
            data['on']['push'] = {}
            data['jobs']['repo-hygiene']['steps'][1]['continue-on-error'] = True
            data['jobs']['candidate-quality']['needs'] = []
        self.mutate_json('.github/workflows/pr-check.yml', change)
        errors = self.errors()
        for expected in ('workflow triggers drift', 'step can skip/ignore failure', 'aggregate dependencies drift'):
            self.assertIn(expected, errors)

    def test_actual_aggregate_command_rejects_non_success(self):
        workflow = json.loads((self.root / '.github/workflows/pr-check.yml').read_text())
        command = workflow['jobs']['candidate-quality']['steps'][0]['run']
        components = ('repo-hygiene', 'rust-checks')
        baseline = {name: {'result': 'success'} for name in components}
        cases = [(baseline, 0), ({}, 1), ({**baseline, 'future': {'result': 'success'}}, 1)]
        for component in components:
            cases.append(({k: v for k, v in baseline.items() if k != component}, 1))
            cases.append(({**baseline, component: {}}, 1))
            cases.extend(({**baseline, component: {'result': state}}, 1)
                         for state in ('failure', 'cancelled', 'skipped', 'neutral', ''))
        for needs, expected in cases:
            with self.subTest(needs=needs):
                result = subprocess.run(['bash', '-c', command], env=dict(os.environ, NEEDS_JSON=json.dumps(needs)),
                                        capture_output=True, text=True)
                self.assertEqual(result.returncode, expected, result.stderr)

    def test_rust_component_and_timeouts_are_exact(self):
        def change(data):
            data['jobs']['rust-checks']['steps'][2]['run'] = 'true'
            data['jobs']['rust-checks']['timeout-minutes'] = 16
            data['jobs']['repo-hygiene']['timeout-minutes'] = 15
        self.mutate_json('.github/workflows/pr-check.yml', change)
        errors = self.errors()
        self.assertIn('Rust check commands/checkout drift', errors)
        self.assertIn('job timeout missing/invalid', errors)

    def test_base_requires_git(self):
        self.assertIn('--base-ref requires a Git repository', self.errors('HEAD'))

    def test_git_ranges_untracked_and_forced_outputs(self):
        self.git('init', '-b', 'dev')
        self.git('add', '.')
        self.git('-c', 'commit.gpgsign=false', 'commit', '-m', 'chore: synthetic baseline')
        base = self.git('rev-parse', 'HEAD')
        self.git('-c', 'commit.gpgsign=false', 'commit', '--allow-empty', '-m', 'docs: synthetic change')
        self.assertEqual(self.errors(base), [])
        self.git('-c', 'commit.gpgsign=false', 'commit', '--allow-empty', '-m', 'Merge fake single-parent commit')
        self.assertTrue(any('not a Conventional Commit' in e for e in self.errors(base)))
        self.assertTrue(any('git rev-parse failed' in e for e in self.errors('missing-ref')))
        (self.root / 'new.md').write_text('bad \n')
        self.assertTrue(any('new.md: trailing whitespace' in e for e in self.errors()))
        (self.root / 'disk.img').write_text('synthetic image\n')
        self.git('add', '-f', 'disk.img')
        self.assertIn('generated/private file is tracked: disk.img', self.errors())

    def test_real_merge_title_is_allowed(self):
        self.git('init', '-b', 'dev')
        self.git('add', '.')
        self.git('-c', 'commit.gpgsign=false', 'commit', '-m', 'chore: synthetic baseline')
        base = self.git('rev-parse', 'HEAD')
        self.git('switch', '-c', 'docs/example')
        self.git('-c', 'commit.gpgsign=false', 'commit', '--allow-empty', '-m', 'docs: synthetic topic')
        self.git('switch', 'dev')
        self.git('-c', 'commit.gpgsign=false', 'merge', '--no-ff', 'docs/example', '-m', 'Merge synthetic topic')
        self.assertEqual(self.errors(base), [])


if __name__ == '__main__':
    unittest.main()
