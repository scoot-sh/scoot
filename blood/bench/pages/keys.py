"""Every key of the pages scoot/keybindings.md and scoot/windows.md, struck. The table names the action beside
the keys: from the same start the key must do what `scoot msg action` does, must do something, and
the same in Blood as in Rust."""
import concurrent.futures, os, re, socket, time
import effects, read

NAMES = {'comma': 'comma', 'period': 'period', 'Space': 'space', '/': 'slash', 'Return': 'Return', 'Escape': 'Escape', 'Tab': 'Tab'}


def struck(cell):
    """The combinations of a cell, as `scoot msg key` takes them: "Super+h / l" is two."""
    out, held = [], []
    for part in re.split(r', | / ', cell.replace('<kbd>', '').replace('</kbd>', '')):
        *more, last = part.split('+'); more = [m.lower() for m in more if m]
        if more: held = more
        if '…' in last: first, end = last.split('…'); out += ['+'.join(held + [str(n)]) for n in range(int(first), int(end) + 1)]
        else: out.append('+'.join(held + [NAMES.get(last, last)]))
    return out


def acts(cell, many):
    """The actions of a cell: `focus-column left|right` is two."""
    word = read.codes(cell)[0]
    if word.endswith(' N'): return [word[:-1] + str(n) for n in range(many)]
    if '|' not in word: return [word] * many
    head, *rest = word.split('|'); return [head] + [head[:head.rindex(' ') + 1 if ' ' in head else head.rindex('-') + 1] + r for r in rest]


def desk(w):
    """Two outputs. On the first ten workspaces; the third, which is shown, has five columns, the middle one of three
    windows with the focus on its second, and a window that floats."""
    c = w.client('a'); w.move(1500, 300); c.window('far'); w.move(300, 300)
    for n in range(10):
        c.window(f'w{n}')
        w.act('focus-workspace', 'down')
    w.act('focus-workspace-index', '2')
    for n in 'pqr': c.window(n)
    w.act('consume-or-expel', 'left'); c.window('s'); w.act('consume-or-expel', 'left')
    for n in 'tu': c.window(n)
    w.act('focus-column', 'left'); w.act('focus-column', 'left'); w.act('focus-window', 'up'); w.act('focus-window', 'up'); w.act('focus-window', 'down')
    f = c.window('floating', size=(300, 200)); w.act('toggle-floating'); w.act('toggle-floating-focus'); w.still(); c.sync(); c.log.clear(); return c


def stands(w, c):
    # A program that is to close is asked: it is its own.
    w.still(); c.sync(); out = ['asked to close ' + l.split('.')[0] for l in c.log if '.close(' in l]
    ws = w.ask(type='windows')['windows']; out += [f"{x['app_id']} {x['output']} {x['workspace']} {list(x['rect'].values())} {'floats' if x['floating'] else ''}{' full' if x['fullscreen'] else ''}{' large' if x['maximized'] else ''}{' focused' if x['focused'] else ''} {x.get('recent')}" for x in ws]
    s = w.ask(type='switcher'); out.append('switcher ' + str({k: v for k, v in s.items() if k != 'type'})); return out


def trial(what, how):
    """The desk after a key or an action, and before."""
    def scene(w):
        c = desk(w); before = stands(w, c)
        if how == 'key':
            try: w.ask(type='key', keys=what)
            except (OSError, ValueError): pass
        else: w.act(*what.split())
        # With the key its modifier comes up, which chooses.
        if how == 'act' and what.startswith('switcher'): w.act('switcher', 'commit')
        try: w.ask(type='locked'); after = stands(w, c)
        except (OSError, ValueError): w.proc.wait(3); after = [f'scoot ended with {w.proc.returncode}']
        if 'spawn' in what or what in RAN or how == 'key': effects.until(w, 'ran', 0.4 if how == 'key' else 2)
        w.note('ran', effects.said_by(w, 'ran')); w.lines += ['after ' + l for l in after]; w.lines += ['before ' + l for l in before]
    scene.flags = ('--outputs', '2'); return scene


RAN = {'show-keymap', 'lock'}
# To where the desk is already.
HERE = {'super+3', 'super+shift+3'}


def check(rust, blood, said, tell):
    effects.talk(); pool = concurrent.futures.ThreadPoolExecutor(int(os.environ.get('SCENES_AT_ONCE', 12))); todo = []
    for s in said:
        if s.page != 'scoot/keybindings.md' or s.kind != 'row' or 'Action' not in s.cells: continue
        if '+drag' in s.key.replace('</kbd>', ''): tell(s, None, 'dragging is in compositor_motion_scenes.py hauling'); continue
        keys = struck(s.key); todo.append((s, keys, [(k, a, [[pool.submit(effects.play, p + '/scoot', '', trial(x, how)) for x, how in ((k, 'key'), (a, 'act'))] for p in (rust, blood)]) for k, a in zip(keys, acts(s.cells['Action'], len(keys)), strict=True)]))
    for s, keys, tries in todo:
        for k, a, ((rk, ra), (bk, ba)) in ((k, a, [[f.result() for f in p] for p in ps]) for k, a, ps in tries):
            part = lambda ls, w: [l[len(w):] for l in ls if l.startswith(w)]
            quit = a == 'quit'; broke = [l for l in bk + ba if 'the scene broke' in l or ('GONE' in l and not quit)]
            if broke: tell(s, False, f'{k}: {broke[0]}'); continue
            tell(s, part(bk, 'after ') + part(bk, 'ran: ') == part(ba, 'after ') + part(ba, 'ran: '), f'{k} does {a}' + ('' if bk == ba else ': NOT SO: ' + str([(x, y) for x, y in zip(bk, ba) if x != y][:4])[:400]), rk == ra)
            ran = part(bk, 'ran: '); moved = part(bk, 'after ') != part(bk, 'before ') or ran != ['nothing'] or k in HERE
            tell(s, moved, f'{k} does something' + ('' if moved else ': NOTHING')); tell(s, bk == rk, f'{k} as in Rust' + ('' if bk == rk else ': NOT SO: ' + str([(x, y) for x, y in zip(rk, bk) if x != y][:3])[:400]))
