"""What the pages of site/src/content/docs state, in the forms that can be asked for: each row
of a table, each block of code, and each setting of a list ("- `key`: what it is. Type: ... Default: ...")."""
import collections, glob, hashlib, os, re

DOCS = os.path.join(os.path.dirname(os.path.realpath(__file__)), '../../../site/src/content/docs')
# page is scoot/layout.md; under is the heading it stands under; key the first cell, or a block's
# language; cells what a table's row says by the head of its column, or the title of a block; text all
# of it; about the code in the bold words before it: `windows` in "**`windows`**, one entry each".
Said = collections.namedtuple('Said', 'page line under kind key cells text about')


def cells(row): return [c.strip().replace('\\|', '|') for c in re.split(r'(?<!\\)\|', row.strip())[1:-1]]


def page(path, name):
    out, under, head, block, about = [], '', None, None, []
    lines = open(path, encoding='utf8').read().split('\n')
    for n, l in enumerate(lines, 1):
        fence = re.match(r'\s*```(\w*)(?: title="([^"]*)")?', l)
        if block:
            if fence: out.append(Said(name, block[0], under, 'block', block[1], dict(title=block[3]), '\n'.join(block[2]), about)); block = None
            else: block[2].append(l)
        elif fence: block, head = (n, fence[1], [], fence[2] or ''), None
        elif m := re.match(r'#+ (.*)', l): under, head, about = m[1], None, []
        elif not l.startswith('|'):
            head = None
            if m := re.match(r'\*\*(`.*?)\*\*', l): about = codes(m[1])
        elif head is None: head = cells(l)
        elif not re.fullmatch(r'\|[ :|-]+\|', l):
            c = cells(l); out.append(Said(name, n, under, 'row', c[0], dict(zip(head, c)), l, about))
    return out + items(name, lines)


def items(name, lines):
    """The settings that stand in a list, with cells Type, Default and Example."""
    out, under, n = [], '', 0
    while n < len(lines):
        l = lines[n]; at = n; n += 1
        if m := re.match(r'#+ (.*)', l): under = m[1]
        if not re.match(r'- `[^`]+`(, `[^`]+`)*:', l): continue
        while n < len(lines) and lines[n].startswith('  '): n += 1
        t = ' '.join(x.strip() for x in lines[at:n]); c = {k: m[1] for k in ('Type', 'Default', 'Example') if (m := re.search(rf'\b{k}s?:? (.*?)(?:\.(?: |$)|$)', t))}
        if 'Type:' in t or 'Example:' in t: out.append(Said(name, at + 1, under, 'item', t[2:t.index(':')], c, t, []))
    return out


def pages(docs=DOCS):
    return [s for f in sorted(glob.glob(docs + '/**/*.md*', recursive=True)) for s in page(f, os.path.relpath(f, docs))]


def option(s):
    """The head of the column with the option's name, in a row about an option of NixOS or home-manager (options.py asks those)."""
    return next((k for k in ('Option', 'Piece / Option') if k in s.cells), None) if s.kind == 'row' and s.page not in ('reference/look-targets.md', 'scootlock/index.md') else None


HAND = os.path.dirname(os.path.realpath(__file__)) + '/read-by-hand.txt'


class ByHand:
    """The rows whose words a script puts into scenes itself: when a page changes one, somebody has to
    read it again. READ=1 takes the page's words as they are now for read."""
    def __init__(self, script):
        self.script, self.seen = script, {}; self.old = [l.rstrip('\n').split(' | ', 3) for l in open(HAND)] if os.path.exists(HAND) else []
    def row(self, s): self.seen[s.page, f'{s.under}: {s.key}'] = (hashlib.sha256(s.text.encode()).hexdigest()[:12], s)
    def end(self, tell):
        if os.environ.get('READ'):
            rows = [r for r in self.old if r[0] != self.script] + [[self.script, p, h, k] for (p, k), (h, _) in self.seen.items()]; open(HAND, 'w').write(''.join(' | '.join(r) + '\n' for r in sorted(rows)))
        else:
            old = {(p, k): h for w, p, h, k in self.old if w == self.script}
            for at, (h, s) in self.seen.items():
                if old.get(at) != h: tell(s, False, f'{s.key}: the page has other words now: read them, mend {self.script}, then READ=1')


def codes(text): return re.findall(r'`([^`]+)`', text)
