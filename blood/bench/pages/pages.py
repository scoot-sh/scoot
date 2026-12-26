#!/usr/bin/env python3
"""pages.py RUST_PROGRAMS BLOOD_PROGRAMS [PART...]: does what the pages of site/ state, with both
programs, and says what did not hold. It reads the statements out of the pages, so a page and the
programs cannot drift apart unseen. What the pages themselves have wrong is in wrong-pages.txt.
SHOW=1 says each thing that was tried, LEFT=1 what no part has met; SCENES_AT_ONCE (12) are played beside each other."""
import collections, os, subprocess, sys

sys.path.insert(0, os.path.dirname(os.path.realpath(__file__)))
import bar, blocks, cards, clock, commands, config, desk, effects, flags, keys, looks, messages, panel, paper, read, reference, settings

PARTS = dict(config=config, effects=effects, keys=keys, commands=commands, messages=messages, blocks=blocks, looks=looks, clock=clock, desk=desk, flags=flags, icons=bar, paper=paper, reference=reference, cards=cards, panel=panel, bar=settings.Of('bar.toml'), modules=settings.Of('bar.toml', page='modules.md'), notify=settings.Of('notify.toml', 'launch.toml', page='scootnotify/|scootlaunch/'))


WRONG = os.path.dirname(os.path.realpath(__file__)) + '/wrong-pages.txt'


def awake(programs):
    """Ends at once where there is nothing to ask: each scene would wait for its program."""
    for name in ('scoot', 'scootbar', 'scootnotify', 'scootlaunch', 'scootbg'):
        try: said, wrong = (subprocess.run([f'{programs}/{name}', w], capture_output=True, text=True, timeout=10) for w in ('--version', '--nonsense'))
        except (OSError, subprocess.TimeoutExpired) as e: sys.exit(f'WRONG  {programs}/{name}: {e}')
        if not said.stdout.startswith(name + ' ') or not wrong.returncode: sys.exit(f'WRONG  {programs}/{name} does not say its version, or takes a word that is none: {said.stdout[:200]!r}, {wrong.returncode}')


def main():
    if len(sys.argv) < 3: sys.exit(__doc__)
    rust, blood = map(os.path.abspath, sys.argv[1:3]); [awake(p) for p in (rust, blood)]; said = read.pages(); held, wrong, idle, tried = set(), {}, {}, 0; parts = sys.argv[3:] or list(PARTS)
    known = {tuple(l.rstrip('\n').split(' | ')[1:]): 0 for l in open(WRONG) if l.split(' | ')[0] in parts}

    def tell(s, good, what, rust_good=True):
        nonlocal tried
        at = (s.page, s.line); tried += good is not None
        for k in known:
            if good is False and not rust_good and s.page == k[0] and what.startswith(k[1]): known[k] += 1; idle[at] = what; return
        if good is None: idle.setdefault(at, what)
        elif good: held.add(at)
        else: wrong.setdefault(at, []).append(what + ('' if rust_good else ' (nor in Rust)'))
        if good is False or os.environ.get('SHOW'): print({True: 'ok    ', False: 'WRONG ', None: '-     '}[good], f'{s.page}:{s.line}', what + ('' if rust_good else ' (nor in Rust)'), flush=True)
    for name in parts: PARTS[name].check(rust, blood, said, tell)
    if parts == list(PARTS): [tell(s, None, 'options.py') for s in said if read.option(s)]
    mended = [k for k, n in known.items() if not n]
    for k in mended: print('MENDED: the page is right now, so take it out of wrong-pages.txt:', *k)
    held -= set(wrong); idle = {k: v for k, v in idle.items() if k not in held and k not in wrong}
    print(f'{len(said)} statements in tables, lists and examples; {len(held)} hold, {len(wrong)} do not, {len(idle)} were met and not tried, {len(said) - len(held) - len(wrong) - len(idle)} not met; {tried} things done; the pages are wrong in {sum(known.values())}')
    if os.environ.get('LEFT'): [print('LEFT  ', n, *k) for k, n in collections.Counter((s.page, s.kind, s.under) for s in said if (s.page, s.line) not in held | set(wrong) | set(idle)).items()]
    sys.exit(1 if wrong or mended else 0)


main()
