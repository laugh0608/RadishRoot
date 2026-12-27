"""Local Markdown conventions shared by the repository and offline map checks."""
import re


def prose_lines(text):
    """Skip fenced examples, including longer closing fences and unterminated examples."""
    fence = None
    for line in text.splitlines():
        if fence:
            if fence.fullmatch(line):
                fence = None
            continue
        opening = re.match(r'^ {0,3}(`{3,}|~{3,})', line)
        if opening:
            marker = opening[1]
            fence = re.compile(r' {0,3}' + marker[0] + '{' + str(len(marker)) + r',}[ \t]*')
        elif not line.startswith(('    ', '\t')):
            yield line


def heading_slug(title):
    title = re.sub(r'\s+#+\s*$', '', title)
    title = re.sub(r'\[([^\]]+)\]\([^)]+\)', r'\1', title)
    return re.sub(r'[^\w -]', '', title.strip().lower()).replace(' ', '-')


def anchors(text):
    """ATX headings with duplicate suffixes, plus explicit HTML anchor targets."""
    explicit = set()
    headings = set()
    counts = {}
    for line in prose_lines(text):
        explicit.update(re.findall(r"""<a\s+(?:id|name)=["']([^"']+)["']""", without_code(line)))
        heading = re.match(r'^ {0,3}#{1,6}\s+(.+)', line)
        if heading:
            base = slug = heading_slug(heading[1])
            while slug in headings:
                counts[base] = counts.get(base, 0) + 1
                slug = f'{base}-{counts[base]}'
            headings.add(slug)
    return explicit | headings


def without_code(line):
    return re.sub(r'(?<!`)(`+)(?!`).*?(?<!`)\1(?!`)', '', line)


def links(text):
    for line in prose_lines(text):
        line = without_code(line)
        yield from re.findall(r'\]\(\s*(<[^>]+>|[^\s)]+)', line)
        reference = re.match(r'^\s*\[[^\]]+\]:\s*(<[^>]+>|\S+)', line)
        if reference:
            yield reference[1]
