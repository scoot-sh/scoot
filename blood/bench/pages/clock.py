"""The clock's formats in scootbar/modules.md: each says what date says of the same second."""
import re, subprocess, time
import commands, read


def told(programs, form):
    """What the clock says with this format, and what date says, in one and the same second."""
    h = commands.House(programs, pictures=False); clock = lambda: subprocess.run(['date', '+' + form], env=dict(h.env, LC_ALL='C'), capture_output=True, text=True).stdout.strip('\n')
    try:
        open(f'{h.at}/home/.config/scoot/bar.toml', 'w').write(f'left = ["clock"]\ncenter = []\nright = []\n[clock]\nformat = "{form}"\n'); h.desk(); h.start('scootbar', 'daemon', there='run/scootbar-wayland-1.sock'); got = ['', '']
        for _ in range(40):
            time.sleep(0.11); was = clock(); said = subprocess.run([programs + '/scootbar', 'msg', 'query', 'clock'], env=h.env, capture_output=True, text=True, timeout=10).stdout; got = [said, was]
            if was == clock() and was in said: break
        return got
    finally: h.end()


def check(rust, blood, said, tell):
    rows = [(s, f) for s in said if s.page == 'scootbar/modules.md' and s.under == 'The clock' and s.kind == 'row' for f in read.codes(s.key) if re.fullmatch(r'%\w', f)]
    # A mark about each, so that it is found again.
    parts = [told(p, ' '.join(f'<{f}>' for _, f in rows)) for p in (rust, blood)]
    for at, (s, f) in enumerate(rows):
        sides = [[re.findall('<([^>]*)>', x)[at:at + 1] for x in p] for p in parts]; ok = [a == b and a != [] and a != [f] for a, b in sides]
        tell(s, ok[1], f'{f} is {sides[1][1]}' + ('' if ok[1] else f': NOT SO: {sides[1][0]}, {parts[1][0][:200]!r}'), ok[0])
