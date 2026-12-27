"""The wallpaper's tables: the [wallpaper] section of scootbg/index.md as config.toml has it and a reload
applies it, the modes of images.md by where the picture lies, the flags of transitions.md, query and the statuses."""
import concurrent.futures, json, os, re, subprocess, time
import commands, read

INDEX, IMAGES, MOVES, CLI = 'scootbg/index.md', 'scootbg/images.md', 'scootbg/transitions.md', 'scootbg/cli.md'
RED, BLUE, WHITE, GREEN = (255, 0, 0), (0, 0, 255), (255, 255, 255), (0, 255, 0)


class Paper(commands.House):
    """Two outputs of 1280x800 and a wallpaper daemon. a.png is 400x200: a white edge of 20, then red, then blue."""
    def __init__(self, programs, **env):
        super().__init__(programs, pictures=False); self.env.update(env); self.conf = f'{self.at}/home/.config/scoot/config.toml'; p = f'{self.at}/home/Pictures/'
        subprocess.run(['magick', '-size', '400x200', 'xc:blue', '-fill', 'red', '-draw', 'rectangle 0,0 199,199', '-fill', 'white', '-draw', 'rectangle 0,0 19,199', p + 'a.png'], check=True)
        for n, c in (('b', 'lime'), ('c.16x10', 'red'), ('c', 'blue')): subprocess.run(['magick', '-size', '64x40', 'xc:' + c, f'{p}{n}.png'], check=True)
        subprocess.run(['cp', p + 'a.png', os.path.dirname(self.conf) + '/near.png'], check=True); self.desk(); self.start('scootbg', 'daemon'); time.sleep(0.3)
    def ask(self, *words): r = subprocess.run([self.programs + '/' + words[0], *words[1:]], env=self.env, cwd=self.at + '/work', capture_output=True, text=True, timeout=20); return r.returncode, r.stdout + r.stderr
    def section(self, text):
        """What a reload says of a file with this section, once the wallpaper stands."""
        open(self.conf, 'w').write(text); r = self.ask('scoot', 'msg', 'reload')[1]; self.ask('scoot', 'msg', 'action', 'reload-wait-wallpaper'); time.sleep(0.5); return r
    def at_(self, *points, output=1):
        f = self.at + '/x.png'; self.ask('scoot', 'msg', 'screenshot', '--no-cursor', '--output', str(output), '--out', f); raw = subprocess.run(['magick', f, '-alpha', 'off', '-depth', '8', 'rgb:-'], capture_output=True).stdout; return [tuple(raw[(y * 1280 + x) * 3:][:3]) for x, y in points]
    def query(self): return json.loads(self.ask('scootbg', 'query')[1])


ENDS_ = [(0, 0), (1279, 799)]
SECTION = {
    # Key: what is said, the section, the points looked at, what is there (on the first output, on the second, or on the first with workspace 2).
    'image': [('from the home', 'image = "~/Pictures/a.png"\nmode = "stretch"', ENDS_, [WHITE, BLUE]), ('beside the file', 'image = "near.png"\nmode = "stretch"', ENDS_, [WHITE, BLUE])],
    'color': [('alone', 'color = "#0000ff"', ENDS_, [BLUE, BLUE]), ('not with an image', 'color = "#0000ff"\nimage = "near.png"', None, None)],
    'mode': [('fit', 'image = "near.png"\nmode = "fit"\nfill = "#00ff00"', [(0, 0), (2, 400)], [GREEN, WHITE]), ('none that is unknown', 'image = "near.png"\nmode = "big"', None, None), ('not without an image', 'color = "#0000ff"\nmode = "fit"', None, None)],
    'fill': [('around it', 'image = "near.png"\nmode = "center"\nfill = "#00ff00"', [(0, 0), (445, 400)], [GREEN, WHITE]), ('not without an image', 'color = "#0000ff"\nfill = "#00ff00"', None, None)],
    'filter': [(f, f'image = "near.png"\nmode = "stretch"\nfilter = "{f}"', ENDS_, [WHITE, BLUE]) for f in ('lanczos3', 'catmull-rom', 'bilinear', 'nearest')] + [('no other', 'image = "near.png"\nfilter = "best"', None, None)],
    'sha256': [('not beside a path', 'image = "near.png"\nsha256 = "' + '0' * 64 + '"', None, None)],
    'transition': [(t, f'color = "#0000ff"\ntransition = "{t}"\nduration-ms = "50"', ENDS_, [BLUE, BLUE]) for t in ('fade', 'wipe', 'grow', 'bloom', 'curtain', 'dawn', 'dusk')] + [('no other', 'color = "#0000ff"\ntransition = "spin"', None, None)],
    'duration-ms': [('0', 'color = "#0000ff"\ntransition = "fade"\nduration-ms = "0"', ENDS_, [BLUE, BLUE]), ('not past 60000', 'color = "#0000ff"\ntransition = "fade"\nduration-ms = "60001"', None, None), ('not without a transition', 'color = "#0000ff"\nduration-ms = "50"', None, None)],
    'easing': [(e, f'color = "#0000ff"\ntransition = "fade"\nduration-ms = "50"\neasing = "{e}"', ENDS_, [BLUE, BLUE]) for e in ('linear', 'ease-in', 'ease-out', 'ease-in-out', 'smooth')] + [('no other', 'color = "#0000ff"\ntransition = "fade"\neasing = "x"', None, None), ('not without a transition', 'color = "#0000ff"\neasing = "linear"', None, None)],
    # Half way, with even steps: which side has the new color.
    'angle': [(f'{a} degrees', f'color = "#0000ff"\ntransition = "wipe"\nfeather = "0"\nduration-ms = "60000"\neasing = "linear"\nangle = "{a}"', at, 'under way') for a, at in (('0', [(4, 400), (1275, 400)]), ('90', [(640, 2), (640, 797)]), ('180', [(1275, 400), (4, 400)]), ('270', [(640, 797), (640, 2)]))],
    'position': [('where it starts', 'color = "#0000ff"\ntransition = "grow"\nfeather = "0"\nduration-ms = "60000"\neasing = "linear"\nposition = "0.25,0.25"', [(320, 200), (960, 600)], 'under way'), ('not past 1', 'color = "#0000ff"\ntransition = "grow"\nposition = "2,0"', None, None)],
    'feather': [('8192', 'color = "#0000ff"\ntransition = "wipe"\nduration-ms = "50"\nfeather = "8192"', ENDS_, [BLUE, BLUE]), ('not past 8192', 'color = "#0000ff"\ntransition = "wipe"\nfeather = "8193"', None, None)],
    'glow': [('a color', 'color = "#0000ff"\ntransition = "bloom"\nduration-ms = "50"\nglow = "#fd8c60"', ENDS_, [BLUE, BLUE]), ('nothing else', 'color = "#0000ff"\ntransition = "bloom"\nglow = "red"', None, None)],
    'output."NAME"': [('that one', 'color = "#0000ff"\n[wallpaper.output."headless-2"]\ncolor = "#ff0000"', ENDS_, [BLUE, BLUE], [RED, RED]), ('it does not take the mode', 'image = "near.png"\nmode = "stretch"\n[wallpaper.output."headless-2"]\nimage = "near.png"', [(0, 0)], [WHITE], [RED])],
    'workspace."NAME"': [('while it is active', 'color = "#0000ff"\n[wallpaper.workspace."2"]\ncolor = "#ff0000"', ENDS_, [BLUE, BLUE], None, [RED, RED])],
    'output."NAME".workspace."WS"': [('it goes over the one for all', 'color = "#0000ff"\n[wallpaper.workspace."2"]\ncolor = "#ff0000"\n[wallpaper.output."headless"]\ncolor = "#0000ff"\n[wallpaper.output."headless".workspace."2"]\ncolor = "#00ff00"', ENDS_, [BLUE, BLUE], None, [GREEN, GREEN])],
    'variant."NAME"': [('in its scheme', 'image = "near.png"\nscheme = "light"\n[wallpaper.variant.l]\nimage = "~/Pictures/b.png"\nscheme = "light"', ENDS_, [GREEN, GREEN]), ('not in the other', 'image = "near.png"\nmode = "stretch"\nscheme = "dark"\n[wallpaper.variant.l]\nimage = "~/Pictures/b.png"\nscheme = "light"', ENDS_, [WHITE, BLUE]), ('not without an image', 'color = "#0000ff"\n[wallpaper.variant.l]\nimage = "~/Pictures/b.png"\nscheme = "light"', None, None)],
    'aspects': [("the nearest to the output's shape", 'image = "~/Pictures/c.png"\naspects = "1:1,16:10"', ENDS_, [RED, RED]), ('not one alone', 'image = "~/Pictures/c.png"\naspects = "1:1"', None, None), ('not two of one ratio', 'image = "~/Pictures/c.png"\naspects = "16:9,32:18"', None, None)],
    'scheme': [('dark or light', 'image = "near.png"\nscheme = "dusk"', None, None)],
    # The clock is anywhere: a day of one part, then the other.
    'times': [('day all day', 'image = "near.png"\ntimes = { dawn = "00:00", day = "00:01", dusk = "23:58", night = "23:59" }\n[wallpaper.variant.d]\nimage = "~/Pictures/b.png"\ntime = "day"', ENDS_, [GREEN, GREEN]), ('no such hour', 'image = "near.png"\ntimes = { day = "25:00" }', None, None)],
}
MODES = {'fill': [RED, BLUE, RED], 'fit': [GREEN, GREEN, WHITE], 'stretch': [WHITE, BLUE, WHITE], 'center': [GREEN, GREEN, GREEN], 'tile': [WHITE, RED, WHITE]}


def applied(programs, text, points, second, third):
    """What stands there with a section, after black. One under way is looked at once the first point has turned."""
    h = Paper(programs)
    try:
        h.section('[wallpaper]\ncolor = "#000000"\n'); said = h.section('[wallpaper]\n' + text + '\n')
        if points is None: # scoot says it of what it reads itself; what the daemon refuses leaves the black.
            time.sleep(0.7); return 'refused' if any('wallpaper' in x for x in json.loads(said).get('refused', [])) or h.at_((5, 5)) == [(0, 0, 0)] else 'it is taken'
        if second == 'under way':
            end = time.time() + 12
            while time.time() < end and (got := h.at_(*points))[0] != BLUE: time.sleep(0.05)
            return got
        out = [h.at_(*points)]
        if second: out.append(h.at_(*points, output=2))
        if third:
            # The second workspace is there once the first has a window.
            h.start(commands.shutil.which('foot'), 'sleep', '600'); time.sleep(0.3); h.ask('scoot', 'msg', 'action', 'focus-workspace', 'down'); time.sleep(0.5); out.append(h.at_(*points))
        return out
    finally: h.end()


def modes(programs):
    h = Paper(programs)
    try:
        out = {}
        for m in (*MODES, None): how = h.ask('scootbg', 'set', '../home/Pictures/a.png', '--fill', '#00ff00', *(['--mode', m] if m else [])); time.sleep(0.3); out[m] = h.at_((0, 0), (1279, 799), (0, 400)) if not how[0] else how
        out['tile again'] = None
        h.ask('scootbg', 'set', '../home/Pictures/a.png', '--mode', 'tile'); time.sleep(0.3); out['tile again'] = h.at_((400, 0), (0, 200), (1200, 600)); return out
    finally: h.end()


GOOD = {'--transition': (['none', 'fade', 'wipe', 'grow', 'bloom', 'curtain', 'dawn', 'dusk'], ['spin'], ''), '--duration-ms': (['0', '60000'], ['-1', '60001', 'x'], 'fade'), '--easing': (['linear', 'ease-in', 'ease-out', 'ease-in-out', 'smooth'], ['x'], 'fade'), '--angle': (['0', '90', '-45.5'], ['x'], 'wipe'), '--position': (['0,0', '1,1', '0.83,0.47'], ['1.1,0', '1', 'x'], 'grow'), '--feather': (['0', '8192'], ['-1', '8193'], 'wipe'), '--glow': (['#fd8c60'], ['red', '#12345'], 'bloom')}
STATUS = {'0': ('query', "set '#010203'", 'clear', 'version'), '1': ("set '#010203' --output nobody", 'set nothing.png'), '2': ("set '#12'", 'set ../home/Pictures/a.png --mode big', 'set ../home/Pictures/a.png --filter best', "set '#010203' --easing linear", "set '#010203' --transition wipe --angle x", 'clear --transition fade', 'set ../home/Pictures', 'set ../home/Pictures/a.png --every 5m', 'set ../home/Pictures --every 5m --no-animate', 'set ../home/Pictures --every 5m --workspace 2')}


def lines(programs):
    h = Paper(programs)
    try:
        out = {(f, v): h.ask('scootbg', 'set', '#010203', *(['--transition', t] if t else []), f, v)[0] for f, (good, bad, t) in GOOD.items() for v in good + bad}
        out |= {n: [h.run('scootbg ' + l)[0] for l in ls] for n, ls in STATUS.items()}; h.ask('scootbg', 'set', '../home/Pictures', '--every', '30m'); h.ask('scootbg', 'set', '#0000ff', '--workspace', '2'); time.sleep(0.4); out['query'] = h.query(); h.ask('scootbg', 'kill'); time.sleep(0.2); out['1'].append(h.run('scootbg query')[0]); return out
    finally: h.end()


def has(x, path):
    """Whether a.b stands somewhere in it."""
    first, _, rest = path.partition('.')
    if isinstance(x, dict): return first in x and (not rest or has(x[first], rest)) or any(has(v, path) for v in x.values())
    return isinstance(x, list) and any(has(v, path) for v in x)


def did(f, *a):
    try: return f(*a)
    except Exception as e: return f'the scene broke: {type(e).__name__} {e}'


def check(rust, blood, said, tell):
    pool = concurrent.futures.ThreadPoolExecutor(int(os.environ.get('SCENES_AT_ONCE', 12))); both = lambda f, *a: [pool.submit(did, f, p, *a) for p in (rust, blood)]; hand = read.ByHand('paper.py')
    todo, mode, line = [], both(modes), both(lines); rows = [s for s in said if s.kind == 'row' and s.page in (INDEX, IMAGES, MOVES, CLI)]
    for s in rows:
        k = (read.codes(s.key) or [s.key])[0]
        if s.page == INDEX and k in SECTION:
            hand.row(s)
            for what, text, points, *want in SECTION[k]: want += [None] * (3 - len(want)); todo.append((s, k, what, want, both(applied, text, points, want[0] if want[0] == 'under way' else want[1], want[2])))
        elif s.page == INDEX and k == 'command': tell(s, None, 'command: wallpaper/bg-stand-ins.steps')
    for s, k, what, want, two in todo:
        r, b = (f.result() for f in two); right = lambda got: got == 'refused' if want[0] is None else isinstance(got, list) and got[0] == BLUE and got[-1] == (0, 0, 0) if want[0] == 'under way' else got == [w for w in want if w]
        tell(s, right(b), f'{k} {what}' + ('' if right(b) else f': NOT SO: {b}'), right(r))
    (rm, bm), (rl, bl) = ([f.result() for f in two] for two in (mode, line))
    if any(isinstance(x, str) for x in (rm, bm, rl, bl)): raise SystemExit(f'WRONG  the wallpaper: {[x for x in (rm, bm, rl, bl) if isinstance(x, str)]}')
    for s in rows:
        k = (read.codes(s.key) or [s.key])[0]
        if s.page == IMAGES and k in MODES: hand.row(s); want = MODES[k]; ok = lambda m: m[k] == want and (k != 'fill' or m[None] == want) and (k != 'tile' or m['tile again'] == [WHITE] * 3); tell(s, ok(bm), f'--mode {k}: {bm[k]}' + ('' if ok(bm) else f': NOT SO, but {want}'), ok(rm))
        elif s.page == MOVES and k in GOOD:
            for v in GOOD[k][0] + GOOD[k][1]: well = v in GOOD[k][0]; tell(s, (bl[k, v] == 0) == well, f'{k} {v} ends with {bl[k, v]}', (rl[k, v] == 0) == well)
        elif s.page == CLI and s.under == '`query`':
            for key in read.codes(s.key): tell(s, has(bl['query'], key), f'query has {key}' + ('' if has(bl['query'], key) else f': NOT SO: {str(bl["query"])[:300]}'), has(rl['query'], key))
        elif s.page == CLI and s.key in STATUS: hand.row(s); tell(s, set(bl[s.key]) == {int(s.key)}, f'{s.key}: {bl[s.key]}', set(rl[s.key]) == {int(s.key)})
    hand.end(tell)
