#!/usr/bin/env python3
"""Refresh the offline task snapshot from the primary MVP plan; check by default."""
import argparse
from datetime import date
from functools import lru_cache
from graphlib import CycleError, TopologicalSorter
import json
from pathlib import Path
import re
import sys
from urllib.parse import unquote, urlsplit

if __name__ == '__main__':
    sys.dont_write_bytecode = True
    import markdown_refs
else:
    from scripts import markdown_refs

ROOT = Path(__file__).resolve().parents[1]
MAP = ROOT / 'docs/architecture/architecture-map.html'
PLAN = ROOT / 'docs/mvp-plan.md'
LINK = re.compile(r'\[([^\]]+)\]\(([^)]+)\)')
DOMAINS = {'kernel-devices', 'storage-files', 'workbench-terminal',
           'operations-recovery', 'installation-lifecycle'}
TASKS = {f'T{i:02}' for i in range(1, 33)}
REQUIREMENTS = {f'FR{i:02}' for i in range(1, 13)}
ACCEPTANCE = {f'AT{i:02}' for i in range(1, 25)}


def require(condition, message):
    if not condition:
        raise ValueError(message)


def script_block(html, name):
    pattern = rf'<script type="application/json" id="{name}">\n(.*?)\n</script>'
    matches = list(re.finditer(pattern, html, re.S))
    require(len(matches) == 1, f'需要唯一的 {name} 数据块')
    return matches[0]


def task_status(checked, description):
    if checked == 'x':
        return '本地已验'
    for marker in ('未开始', '待开始', '进行中', '待验收', '阻塞', '暂停'):
        if description.startswith(marker):
            return '待开始' if marker == '未开始' else marker
    raise ValueError(f'未勾选任务需要明确执行状态：{description}')


def identifiers(text, prefix, allowed, owner):
    """Expand the plan's explicit lists or inclusive ranges without hiding duplicates."""
    found = set()
    for part in text.split('、'):
        span = re.fullmatch(rf'{prefix}(\d\d)(?:[–-]{prefix}(\d\d))?', part, re.ASCII)
        require(span, f'{owner} 的 {prefix} 格式错误：{part}')
        start, end = int(span[1]), int(span[2] or span[1])
        require(start <= end, f'{owner} 的范围倒置：{part}')
        for i in range(start, end + 1):
            key = f'{prefix}{i:02}'
            require(key in allowed and key not in found, f'{owner} 的编号未知或重复：{key}')
            found.add(key)
    return found


def check_traceability(lines):
    scope = set()
    coverage = {}
    matrix = {}
    for row in lines:
        if row.startswith('| FR'):
            cells = row.strip('|').strip().split(' | ')
            key = cells[0]
            require(key in REQUIREMENTS, f'未知需求：{key}')
            if len(cells) == 3:
                require(key not in scope, f'需求定义重复：{key}')
                scope.add(key)
            else:
                require(len(cells) == 2 and key not in coverage, f'需求索引重复或格式错误：{key}')
                coverage[key] = identifiers(cells[1], 'AT', ACCEPTANCE, key)
        elif row.startswith('| AT'):
            cells = row.strip('|').strip().split(' | ')
            key, _, refs = cells[0].partition('<br>')
            require(len(cells) == 5 and all(cells) and key in ACCEPTANCE and key not in matrix,
                    f'验收矩阵编号重复、未知或格式错误：{key}')
            # Keep the five-column report input accepted by prepare-acceptance.py.
            require(re.fullmatch(r'FR\d\d( FR\d\d)*', refs), f'{key} 的需求列格式错误')
            matrix[key] = identifiers(refs.replace(' ', '、'), 'FR', REQUIREMENTS, key)
    require(set(matrix) == ACCEPTANCE, '验收矩阵须包含 AT01–AT24')
    require(scope == set(coverage) == REQUIREMENTS, '需求定义与覆盖索引须包含 FR01–FR12')
    for key, expected in coverage.items():
        actual = {at for at, refs in matrix.items() if key in refs}
        require(expected == actual, f'{key} 覆盖索引与验收矩阵不符：{sorted(expected ^ actual)}')


def check_tasks(tasks, topics):
    by_id = {task['id']: task for task in tasks}
    require(set(by_id) == TASKS and len(tasks) == len(TASKS), '任务正文须唯一覆盖 T01–T32')
    graph = {}
    acceptance = {}
    for key, task in by_id.items():
        upstream = task['up']
        require(set(upstream) <= TASKS and len(upstream) == len(set(upstream)), f'{key} 前置任务未知或重复')
        graph[key] = upstream
        acceptance[key] = identifiers(task['tags'], 'AT', ACCEPTANCE, key)
    try:
        TopologicalSorter(graph).prepare()
    except CycleError as error:
        raise ValueError('前置任务成环：' + ' → '.join(error.args[1])) from error

    require(len(topics) == 16 and {t[0] for t in topics.values()} == DOMAINS, '能力地图须包含五条主线与 16 个子专题')
    for parent, (_, stages, tests) in topics.items():
        children = [t for t in tasks if t['parent'] == parent]
        actual = {t['stage'] for t in children}
        require(actual and sorted(actual) == sorted(stages.split(' / ')), f'{parent} 子专题阶段与任务不符')
        expected = identifiers(tests, 'AT', ACCEPTANCE, parent)
        union = set().union(*(acceptance[t['id']] for t in children))
        require(union == expected, f'{parent} 子专题验收关联与任务不符：{sorted(expected ^ union)}')


def task_snapshot(plan, nodes):
    """Join the capability index (ownership/anchors) with the original task sections."""
    by_topic = {(n['parent'], n['title']): n['id'] for n in nodes}
    owners = {}
    tags = {}
    topics = {}
    tasks = []
    domain = stage = None
    in_topics = False
    prose = list(markdown_refs.prose_lines(plan))
    check_traceability(prose)
    lines = iter(prose)
    for line in lines:
        anchor = re.fullmatch(r'<a id="([\w-]+)"></a>', line)
        if anchor:
            domain = anchor[1]
            if domain == 'capability-map':
                in_topics = True
            elif domain == 'planning-state-sources':
                in_topics = False
        if in_topics and line.startswith('| ') and '[T' in line:
            topic, requirements, links, stages, tests = line.strip('|').strip().split(' | ')
            parent = by_topic.get((domain, topic))
            require(parent, f'导图缺少子专题 {domain} / {topic}')
            require(parent not in topics, f'子专题重复：{topic}')
            topics[parent] = (domain, stages, tests)
            identifiers(re.sub(r'（[^）]+）$', '', requirements), 'FR', REQUIREMENTS, topic)
            tags[parent] = requirements
            for task, url in LINK.findall(links):
                require(task in TASKS and task not in owners, f'{task} 未知或重复归属')
                owners[task] = (parent, '../mvp-plan.md' + url)
        phase = re.match(r'^## \d+ (M\d+) .*任务$', line)
        if phase:
            stage = phase[1]
        heading = re.fullmatch(r'### (T\d+) (.+)', line)
        if not heading:
            continue
        key, title = heading.groups()
        require(key in owners and stage, f'{key} 缺少归属或阶段')
        section = []
        for row in lines:
            section.append(row)
            if row.startswith('**交付：**'):
                break
            require(not row.startswith('#'), f'{key} 缺少交付行')
        body = '\n'.join(section)
        state = re.search(r'^- \[([ x])\] (?:状态：)?(.+)$', body, re.M)
        relations = re.search(r'前置：(.+?) · 验收关联：(.+)$', body, re.M)
        require(state and relations and section[-1].startswith('**交付：**'), f'{key} 任务格式不完整')
        upstream, acceptance = relations.groups()
        require(upstream == '无' or re.fullmatch(r'T\d+(、T\d+)*', upstream), f'{key} 前置格式未知')
        parent, url = owners[key]
        require(url == '../mvp-plan.md#' + markdown_refs.heading_slug(f'{key} {title}'), f'{key} 任务契约链接错绑')
        links = LINK.findall(state[2])
        expected = f'topics/{topics[parent][0]}.md#{key.lower()}'
        require([href for label, href in links if label == '通过条件'] == [expected],
                f'{key} 通过条件须指向所属专题的同号任务')
        refs = {'任务契约': url}
        refs.update((label, '../' + target) for label, target in links)
        note = LINK.sub(r'\1', state[2]).replace('`', '')
        tasks.append(dict(id=key, parent=parent, title=title, stage=stage,
                          status=task_status(state[1], state[2]), note=note,
                          scope=section[-1].removeprefix('**交付：**').replace('`', ''),
                          tags=acceptance, up=re.findall(r'T\d+', upstream), refs=refs))
    check_tasks(tasks, topics)
    return tags, tasks


@lru_cache(maxsize=None)
def anchors(path):
    return markdown_refs.anchors(path.read_text(encoding='utf-8'))


def check_ref(url):
    parts = urlsplit(url)
    path = (MAP.parent / unquote(parts.path)).resolve()
    require(not (parts.scheme or parts.netloc) and not parts.path.startswith('/')
            and path.is_relative_to(ROOT) and path.is_file(), f'无效的仓库依据 {url}')
    if parts.fragment:
        require(path.suffix == '.md' and unquote(parts.fragment) in anchors(path), f'依据章节不存在 {url}')


def check_contracts(tasks):
    """Check both directions even when a mistaken link points to an existing anchor."""
    by_id = {task['id']: task for task in tasks}
    seen = set()
    for domain in sorted(DOMAINS):
        path = PLAN.parent / 'topics' / f'{domain}.md'
        text = '\n'.join(markdown_refs.prose_lines(path.read_text(encoding='utf-8')))
        for section in re.split(r'(?=^<a id="t\d+"></a>$)', text, flags=re.M)[1:]:
            key = re.match(r'<a id="(t\d+)">', section)[1].upper()
            require(key in by_id and key not in seen, f'{key} 专题契约未知或重复')
            seen.add(key)
            task = by_id[key]
            require(task['refs']['通过条件'] == f'../topics/{domain}.md#{key.lower()}',
                    f'{key} 专题契约归属错误')
            title = section.partition('\n')[2].lstrip().partition('\n')[0]
            require(title == f"### {key} {task['title']}", f'{key} 专题契约标题错绑')
            targets = [url for label, url in LINK.findall(section) if label == '任务、前置与证据']
            require(targets == [task['refs']['任务契约']], f'{key} 专题契约回链错绑')
    require(seen == set(by_id), f'缺少专题契约：{sorted(set(by_id) - seen)}')


def validate(data, tasks):
    date.fromisoformat(data['reviewed'])
    nodes = data['nodes'] + tasks
    ids = {n['id'] for n in nodes}
    require(len(ids) == len(nodes), '节点 ID 重复')
    require([n['id'] for n in nodes if not n['parent']] == ['root'], '需要唯一根节点 root')
    parents = {n['id']: n['parent'] for n in nodes}
    phases = {p['id'] for p in data['phases']}
    require(len(data['phases']) == 6 and {t['stage'] for t in tasks} == phases == {f'M{i}' for i in range(6)},
            '阶段导航与 M0–M5 任务阶段不符')
    for n in nodes:
        key = n['id']
        require(all(n.get(f) for f in ('id', 'title', 'note', 'stage', 'status', 'refs')), f'{key} 信息不全')
        require(set(re.findall(r'M\d+', n['stage'])) <= phases, f'{key} 阶段不存在')
        seen = {key}
        parent = n['parent']
        while parent:
            require(parent in parents and parent not in seen, f'{key} 的归属断开或成环：{parent}')
            seen.add(parent)
            parent = parents[parent]
        upstream = n.get('up', [])
        require(set(upstream) <= ids - {key} and len(upstream) == len(set(upstream)), f'{key} 上游引用错误')
        for url in n['refs'].values():
            check_ref(url)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--write', action='store_true', help='只更新 HTML 内的派生任务数据')
    args = parser.parse_args()
    html = MAP.read_text(encoding='utf-8')
    data = json.loads(script_block(html, 'architecture')[1])
    tags, tasks = task_snapshot(PLAN.read_text(encoding='utf-8'), data['nodes'])
    validate(data, tasks)
    check_contracts(tasks)
    for url in re.findall(r'<a href="([^"]+)"', html):
        check_ref(url)
    block = script_block(html, 'plan-snapshot')
    # One record per line keeps individual task changes reviewable.
    def encode(obj):
        return json.dumps(obj, ensure_ascii=False).replace('<', r'\u003c')
    snapshot = '{"topics": ' + encode(tags) + ',\n"tasks": [\n' + ',\n'.join(map(encode, tasks)) + '\n]}'
    if snapshot != block[1]:
        require(args.write, '任务快照与 MVP 规划不符，运行 python3 scripts/sync-architecture-map.py --write')
        MAP.write_text(html[:block.start(1)] + snapshot + html[block.end(1):], encoding='utf-8')
    print(f'架构导图已核对：{len(data["nodes"])} 个架构节点，{len(tasks)} 项任务')
    return 0


if __name__ == '__main__':
    try:
        sys.exit(main())
    except (OSError, ValueError, KeyError, TypeError, IndexError) as exc:
        sys.exit(f'架构导图检查失败：{exc}')
