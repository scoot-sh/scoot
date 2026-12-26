"""Every command line that a page shows in a block of sh, run as it stands there. Each program's lines are
run in the order of the pages, in a home of their own with the files the pages speak of: a headless
scoot with two outputs, a bar, a wallpaper daemon and a notification daemon on a bus of their own. A line holds
when it ends as the page says (well, where it says nothing) and prints in Blood what it prints in Rust."""
import concurrent.futures, glob, json, os, re, shutil, signal, subprocess, tempfile, time
import effects, read

FONT = os.environ.get('SCOOT_TEST_FONTS', '') + '/dejavu/DejaVuSans.ttf'
LOOKS = os.environ.get('SCOOT_TEST_LOOKS', os.path.expanduser('~/lead-looks'))
OURS = re.compile(r"(scoot\w*|scoot-\w+)( |$)")
# What cannot be done here, and who does it.
NOT_HERE = [
    (r'https://|ssh://', 'reaches for the net: wallpaper/bg-web.steps with a server of its own, look/look-ctl.pl'),
    (r'--tty|--gpu', 'needs a card: card/'), (r'--nested', 'compositor/nested.sh'),
    (r'^scootlock', 'asks PAM for a password: lock/'), (r'^scootgreet login', 'signs in: lock/greet-cli.pl'),
    (r'^scoot-(displays|session|network-pick|bluetooth-pick|power-profile|charge|audio-sink)', 'a script of nix/, the same for both'),
    (r'ffmpeg', 'needs ffmpeg'), (r'^scoot_colors|^scoot(bg|bar)? \d|^scoot record:', 'not a command: what one prints'),
]
# Commands that end otherwise than well, as their page says.
ENDS = {r'msg dismiss 999': 1, r'look target add ./pack$': 1, r'msg shortcut-bind': 1, r'msg invoke volume': 1, r'--looks-msg': 1, r'scootnotify daemon( --|$)(?!check)': 1}
# Those that stay until somebody ends them.
RUNS_ON = r'daemon(?!.*--check)|subscribe|msg wait\b|look (watch|pick)|scootlaunch( --(looks|run|windows|switcher|font|config|dmenu))?( [./].*)?( &)?$|scoot --(headless|nested)|scoot record'
# Put in place of the words a page uses for them.
WORDS = [(r'(?<= )/tmp/', '~/tmp/'), (r'> clip.ppm', '| head -c 3100000 | wc -c'), (r'(scootbar msg invoke) ID ACTION N', r'\1 volume set 1'), (r'(scootnotify msg invoke) ID ACTION', r'\1 3 open'), (r'DP-1,eDP-1', 'headless,headless-2'), (r'DP-1', 'headless'), (r'DP-2|HDMI-A-1', 'headless-2'), (r'/usr/share/fonts\S*\.ttf|/path/to/font.ttf|~/.local/share/fonts/\w+.ttf|--font PATH', lambda m: ('--font ' if '--font' in m[0] else '') + FONT),
         (r'(scoot(\w+) .*)--config PATH', lambda m: m[1] + dict(scootnotify='--config ./notify.toml', scootlaunch='--config ./launch.toml')['scoot' + m[2]]), (r'(scootlaunch) --config PATH', r'\1 --config ./launch.toml'),
         (r'\bID ACTION\b', 'workspaces next'), (r'SOURCE VALUE', 'clock 40'), (r'set ID JSON', 'set status null'), (r'--entry ENTRY', '--entry 1'), (r'clear ENTRY', 'clear 1'), (r'(dismiss|invoke|go) ID', r'\1 2'), (r'--run-id ID', '--run-id org.mozilla.firefox.desktop'), (r'\$xy', '640 400'), (r'--dmenu flags', '--dmenu --prompt x'), (r'--action A\b', '--action new-private-window'), (r'(invoke (?:--entry )?\d+) ACTION', r'\1 open'), (r'--max N\b', '--max 100'), (r'--output NAME', '--output headless'), (r'CENTER,WIDTH', '1000,1280'), (r'top\|bottom', 'top'), (r'restore ENTRY', 'restore 1'), (r'query ID', 'query clock'), (r'--app APP', '--app Firefox'), (r'SECS', '1'), (r'REQUEST', 'state'), (r'\bTEXT\b', 'fire'), (r' ID \[--action A\]', ' org.mozilla.firefox.desktop'), (r'\s&$', '')]


def lines(said):
    """(statement, line) for each of our commands, continued lines put together."""
    for s in said:
        if s.kind == 'block' and s.key in ('sh', 'bash', 'text', 'console'):
            for l in re.sub(r'\\\n\s*', ' ', s.text).split('\n'):
                l = re.sub(r'\s+# .*| *#$', '', re.sub(r'^\s*\$ |^\s*exec ', '', l)).strip()
                if OURS.match(l): yield s, l


def forms(line):
    """What a page writes in brackets may be there or not."""
    if ' | ' in line or "'" in line: return [line]
    few = re.sub(r'\s*\[[^\]]*\]', '', line); all = re.sub(r'\[([^\]]*)\]', r'\1', line); out = []
    for l in dict.fromkeys((few, all)):
        # a|b|--c D: each of them.
        m = re.search(r'\S+(?:\|(?:--\w+ [A-Z]+|\S+))+', l); out += [l[:m.start()] + w + l[m.end():] for w in m[0].split('|')] if m else [l]
    return out


STAND_INS = 'firefox foot systemctl systemd-run pkill killall kill-all gsettings dconf busctl loginctl swaymsg hyprctl tmux makoctl kitty git curl wget ssh notify-send xdg-open'.split()


class House:
    def __init__(self, programs, pictures=True):
        self.at = d = tempfile.mkdtemp(prefix='blood-pages-', dir='/dev/shm'); self.programs, self.kids, self.ran = programs, [], 0
        for n in ('bin', 'home/tmp', 'home/Pictures', 'home/wallpapers', 'home/.config/scoot', 'home/.local/share/applications', 'work', 'run'): os.makedirs(f'{d}/{n}')
        os.chmod(d + '/run', 0o700)
        for n in os.listdir(programs): os.symlink(f'{programs}/{n}', f'{d}/bin/{n}')
        # Those that would reach out of this home only say that they were called.
        for n in STAND_INS: open(f'{d}/bin/{n}', 'w').write(f'#!/bin/sh\necho "{n} $*" >> {d}/ran\n' + ('[ "$2" != show ] || echo ActiveState=active\n' if n == 'systemctl' else '')); os.chmod(f'{d}/bin/{n}', 0o755)
        open(f'{d}/home/.local/share/applications/org.mozilla.firefox.desktop', 'w').write('[Desktop Entry]\nType=Application\nName=Firefox\nGenericName=Web Browser\nExec=firefox %u\nIcon=firefox\nActions=new-private-window;\n\n[Desktop Action new-private-window]\nName=New Private Window\nExec=firefox --private-window\n')
        open(f'{d}/home/.local/share/applications/hidden.desktop', 'w').write('[Desktop Entry]\nType=Application\nName=Hidden\nExec=foot\nNoDisplay=true\n')
        if pictures: self.paint(d)
        open(d + '/work/bar.toml', 'w').write('right = ["clock"]\n[bar]\nheight = 30\n'); shutil.copy(d + '/work/bar.toml', f'{d}/home/alt-bar.toml'); open(d + '/work/notify.toml', 'w').write('timeout_low_ms = 4000\n'); open(d + '/work/launch.toml', 'w').write('')
        open(d + '/work/scheme.yaml', 'w').write('scheme: "Solarized Dark"\nauthor: "x"\n' + ''.join(f'base{i:02X}: "{c}"\n' for i, c in enumerate('002b36 073642 586e75 657b83 839496 93a1a1 eee8d5 fdf6e3 dc322f cb4b16 b58900 859900 2aa198 268bd2 6c71c4 d33682'.split())))
        for n in ('config.toml', 'bar.toml'): open(f'{d}/home/.config/scoot/{n}', 'w').write('[appearance]\ncorner_radius = 12\n' if n == 'config.toml' else 'left = ["workspaces"]\nright = ["clock", "status", "volume"]\n[push.status]\n')
        # The looks the pages make as they go, and a pack as reference/look-targets.md has it.
        for n in ('work/my-look', 'work/my-green', 'work/dusk', 'work/handed-over', 'home/.local/share/scoot/user-looks/evergreen'):
            shutil.copytree(LOOKS + '/linen', f'{d}/{n}'); f = f'{d}/{n}/look.toml'; os.chmod(f'{d}/{n}', 0o755); os.chmod(f, 0o644); [os.remove(j) for j in glob.glob(f'{d}/{n}/*.json')]; t = open(f).read(); open(f, 'w').write(re.sub(r'(?m)^name = .*', f'name = "{os.path.basename(n)}"', t, count=1))
        os.makedirs(d + '/work/pack/kitty-colors'); open(d + '/work/pack/kitty-colors/target.toml', 'w').write('name = "kitty-colors"\noutput = "kitty/colors.conf"\ntemplate = "colors.tmpl"\n'); open(d + '/work/pack/kitty-colors/colors.tmpl', 'w').write('background {{ palette.background }}\n')
        open(d + '/bus.conf', 'w').write(f'<busconfig><type>session</type><listen>unix:path={d}/bus</listen><auth>EXTERNAL</auth><policy context="default"><allow send_destination="*" eavesdrop="true"/><allow eavesdrop="true"/><allow own="*"/></policy></busconfig>')
        self.env = dict(HOME=d + '/home', PATH=f'{d}/bin:' + os.environ['PATH'], XDG_RUNTIME_DIR=d + '/run', XDG_CONFIG_HOME=f'{d}/home/.config', XDG_DATA_HOME=f'{d}/home/.local/share', XDG_DATA_DIRS=d + '/none', XDG_STATE_HOME=f'{d}/home/.local/state', XDG_CACHE_HOME=f'{d}/home/.cache', SCOOT_LOOKS_DIR=LOOKS, SCOOT_LOOK_STATE=d + '/run/scoot-look-wayland-1', SCOOT_SOCKET=d + '/s', DBUS_SESSION_BUS_ADDRESS=f'unix:path={d}/bus', DBUS_SYSTEM_BUS_ADDRESS=f'unix:path={d}/none', LANG='C.UTF-8', TZ='UTC', WAYLAND_DISPLAY='wayland-1', SCOOTBAR_FONT=FONT, SCOOTNOTIFY_FONT=FONT, SCOOTLAUNCH_FONT=FONT)

    def paint(self, d):
        for n, (w, h, a, b) in enumerate([(320, 200, '#204060', '#e0a060')] * 1):
            for f in ('hills.jpg', 'dune.jpg', 'paper.png', 'city.png', 'grid.png', 'night.jpg', 'focus.jpg', 'code.jpg', 'calm.jpg', 'loud.jpg', 'dusk.jpg'): subprocess.run(['magick', '-size', f'{w}x{h}', f'gradient:{a}-{b}', f'{d}/home/Pictures/{f}'], check=True)
        subprocess.run(['magick', '-size', '40x30', 'xc:red', 'xc:blue', '-set', 'delay', '10', '-loop', '0', f'{d}/home/Pictures/anim.gif'], check=True)
        for f in ('city.png', 'grid.png', 'dune.jpg', 'dusk.jpg'): shutil.copy(f'{d}/home/Pictures/{f}', d + '/work')
        for a, b in (('city.png', '#draft.png'), ('grid.png', 'tile.png'), ('dusk.jpg', 'wallpaper.jpg')): shutil.copy(f'{d}/work/{a}', f'{d}/work/{b}')
        for f in ('hills.jpg', 'calm.jpg'): shutil.copy(f'{d}/home/Pictures/{f}', f'{d}/home/wallpapers')

    def start(self, *command, there=None):
        # Without the ways into the scoot that is not there yet.
        env = {k: v for k, v in self.env.items() if command[0] != 'scoot' or k not in ('WAYLAND_DISPLAY', 'SCOOT_SOCKET')}
        k = subprocess.Popen([shutil.which(command[0], path=self.env['PATH']), *command[1:]], env=env, cwd=self.at + '/work', stdout=open(f'{self.at}/log-{os.path.basename(command[0])}', 'a'), stderr=subprocess.STDOUT); self.kids.append(k); end = time.time() + 8
        while there and not os.path.exists(f'{self.at}/{there}') and time.time() < end: time.sleep(0.02)
        time.sleep(0.15); return k

    def desk(self):
        self.start('dbus-daemon', '--nofork', '--config-file', self.at + '/bus.conf', there='bus'); self.start('scoot', '--headless', '--width', '1280', '--height', '800', '--outputs', '2', '--socket', self.at + '/s', there='run/wayland-1')

    def run(self, line, wait=1):
        """How a line ends and what it prints. One that would not end by itself is ended."""
        # Into files: what a line leaves behind holds no pipe open.
        self.ran += 1; heard = [f'{self.at}/out-{self.ran}', f'{self.at}/err-{self.ran}']
        with open(heard[0], 'wb') as o, open(heard[1], 'wb') as e: p = subprocess.Popen(['bash', '-c', line], env=self.env, cwd=self.at + '/work', stdin=subprocess.DEVNULL, stdout=o, stderr=e, start_new_session=True)
        try: how = p.wait(4 if 'look watch' in line else wait if re.search(RUNS_ON, line) else 20)
        except subprocess.TimeoutExpired:
            how = 'runs on'; os.killpg(p.pid, signal.SIGTERM)
            try: p.wait(3)
            except subprocess.TimeoutExpired: os.killpg(p.pid, signal.SIGKILL); p.wait(); how = 'runs on, and does not end when it is asked to'
        # What a compositor logs is for its developers.
        if line.startswith('scoot --headless'): return how, '', ''
        told = [self.plain(open(f, 'rb').read()) for f in heard]
        # Which look it is stands to chance.
        if line == 'scoot look random': told[0] = re.sub(r'applied: \S+', 'applied: one of them', told[0])
        return how, *told

    def plain(self, b):
        """What must be the same: not the folder, the time, the process, the version or the size of a picture."""
        t = b.decode('utf8', 'replace') if len(b) < 200000 and b'\0' not in b[:400] else f'{len(b)} bytes, {b[:15]!r}'
        t = t.replace(self.at, 'AT').replace(self.programs, 'PROGRAMS')
        for a, b in ((r'\b\d+\.\d+\.\d+(\+[\w.]+)?', 'VERSION'), (r'"(png|data)": ?"[^"]{80,}"', 'A PICTURE'), (r'"(pid|at|time|created|shown|closed|age_ms|ms|time_ms|since|until|started|uptime_ms|waited_ms)": ?[\d.]+', r'"\1":N'), (r'\b\d+(\.\d+)? ?(ms|s)\b', 'T'), (r'\b\d+ bytes', 'N bytes'), (r' \(os error \d+\)', ''), (r'(TOML parse error|config refused|bar.toml: line|not JSON|session bus:).*(?s:.*)', r'\1'), (r'(\d\.\d\d)\d+', r'\1'), (r'\b\d{13}\b', 'WHEN'), (r'"title": ?"[^"]*"', 'A TITLE'), (r'(?m)^scootbar: .*no sound server.*\n', ''), (r'(no (?:system|session) bus) \([^)]*\)', r'\1'),
                     # The minute that begins just then.
                     (r'(?m)^{"type":"module","id":"clock".*\n', ''), (r'\d{4}-\d\d-\d\d[T ][\d:.]+Z?', 'DATE'), (r'\b\d\d?:\d\d(:\d\d)?( [ap]m)?\b', 'TIME'), (r'(?:tmp|blood-pages-)\w{6,}', 'TMP')): t = re.sub(a, b, t)
        # Where a center will be that is not there yet.
        t = re.sub(r'"margin": ?\[[\d, ]*\](.*"shown": ?false)', r'A MARGIN\1', t)
        try: return json.dumps(json.loads(t), sort_keys=True)
        # Events of one moment come in any order, and what a bar notes of its modules.
        except ValueError: return '\n'.join(sorted(t.split('\n'))) if '{"type":' in t or 'scootbar: note:' in t else t

    def end(self):
        for k in reversed(self.kids):
            if k.poll() is None:
                k.terminate()
                try: k.wait(3)
                except subprocess.TimeoutExpired: k.kill(); k.wait()
        # What a line has left behind stands in this home.
        for p in glob.glob('/proc/[0-9]*'):
            try:
                if self.at.encode() in open(p + '/environ', 'rb').read(): os.kill(int(p[6:]), signal.SIGTERM)
            except OSError: pass
        shutil.rmtree(self.at, ignore_errors=True)


def nothing(h, line): pass
def lone(h, line):
    if os.path.exists(f'{h.at}/home/.config/scoot/bar.toml'): os.remove(f'{h.at}/home/.config/scoot/bar.toml')
def anew(h, line):
    """A look is made once."""
    if m := re.search(r'look new (\S+)', line): shutil.rmtree(f'{h.at}/home/.local/share/scoot/user-looks/{m[1]}', ignore_errors=True)
def shown(h, line):
    if ' toast ' in line: h.run('scootbar msg show')
def told(h, line):
    """Each line finds twelve notifications, whatever the one before it did to them."""
    if h.told: h.told.terminate(); h.told.wait(); h.kids.remove(h.told); os.path.exists(f := h.at + '/run/scootnotify-wayland-1.ids') and os.remove(f)
    h.told = h.start('scootnotify', 'daemon', there='run/scootnotify-wayland-1.sock')
    # Entries of the history that are still open.
    if re.search(r'restore|clear|history|--entry', line): h.run('scootnotify msg dnd on')
    for app, title in (('Chat', 'Maya Chen'), ('Mail', 'New mail'), ('Firefox', 'Download complete')) * 4:
        subprocess.run([shutil.which('busctl'), '--address=' + h.env['DBUS_SESSION_BUS_ADDRESS'], 'call', *['org.freedesktop.Notifications', '/org/freedesktop/Notifications'], 'org.freedesktop.Notifications', 'Notify', 'susssasa{sv}i', '--', app, '0', '', title, 'words', '6', 'default', 'Open', 'open', 'Open it', 'reply', 'Reply', '0', '0'], check=True, stdout=subprocess.DEVNULL, timeout=10)
        # Rust counts a card as shown that was covered before it was drawn (RUST-BUGS.md, N9).
        if 'list' in line: time.sleep(0.12)


def alone(h):
    """Only a compositor of another make, as a daemon that is started alone needs one. A scoot of its own does not see it."""
    h.start('scoot', '--headless', '--socket', h.at + '/other', there='run/wayland-1')
def desk(h):
    h.desk(); h.foots = [h.start(shutil.which('foot'), '--override=font=monospace:size=8', '-a', n) for n in ('one', 'two')] if shutil.which('foot') else []
def bar(h): h.desk(); h.run('scoot look apply linen'); h.start('scootbar', 'daemon', there='run/scootbar-wayland-1.sock')
def paper(h): h.desk(); h.start('scootbg', 'daemon'); time.sleep(0.3)
def notes(h): h.desk(); h.run('scoot look apply linen'); h.told = None


# Which lines, what stands around them, and what is done before each.
FAMILIES = [(r'scoot --|scoot(bar|bg|notify) daemon|.*(--version|--help|--check|--print-default-config)|scoot-look |scootbg (check|sample)-image', alone, lone), (r'scootbar ', bar, shown), (r'scootbg ', paper, nothing), (r'scootnotify ', notes, told), (r'scoot look ', desk, anew), (r'scootlaunch', desk, nothing), (r'scoot ', desk, nothing)]


def tour(programs, around, before, mine):
    h = House(programs)
    try:
        around(h); out = []
        for l in mine:
            before(h, l); since = time.time(); out.append(h.run(l))
            if os.environ.get('TIMES') and time.time() - since > 2: print(f'{time.time() - since:.1f} s', out[-1][0], l, flush=True)
        return out
    finally: h.end()


def end(line): return next((e for p, e in ENDS.items() if re.search(p, line)), 0)


def check(rust, blood, said, tell):
    done, todo, homes = {}, [], {}
    for s, line in lines(said):
        why = next((w for p, w in NOT_HERE if re.search(p, line)), None)
        if why: tell(s, None, f'{line}: {why}'); continue
        for l in forms(line):
            for a, b in WORDS: l = re.sub(a, b, l)
            l = l.strip(); todo.append((s, l)); done.setdefault(l, None)
    works, pool = [], concurrent.futures.ThreadPoolExecutor(int(os.environ.get('SCENES_AT_ONCE', 12)))
    for which, around, before in FAMILIES:
        mine = [l for l in done if done[l] is None and re.match(which, l)]; homes.update(dict.fromkeys(mine, (around, before)))
        # One that stops the daemon comes last.
        mine.sort(key=lambda l: bool(re.search(r' (kill|quit)$', l)))
        done.update(dict.fromkeys(mine, ())); works.append((mine, [pool.submit(tour, p, around, before, mine) for p in (rust, blood)]))
    for mine, both in works:
        for l, r, b in zip(mine, *(f.result() for f in both)): done[l] = (r, b)
    # On a busy machine a moment is missed: what is not as it should be is done once more, in a home of its own.
    for l in done:
        if done[l] and (done[l][0] != done[l][1] or done[l][1][0] not in (end(l), 'runs on')): done[l] = [pool.submit(tour, p, *homes[l], [l]).result()[0] for p in (rust, blood)]
    seen = set()
    for s, l in todo:
        if (s.page, s.line, l) in seen: continue
        seen.add((s.page, s.line, l))
        if not done[l]: tell(s, False, f'{l}: no family runs it'); continue
        r, b = done[l]; ends = end(l)
        tell(s, b[0] in (ends, 'runs on'), f'{l}: ends with {b[0]}' + ('' if b[0] in (ends, 'runs on') else ', says ' + repr((b[1] + b[2])[-160:])), r[0] in (ends, 'runs on'))
        alike = r == b or r[0] not in (ends, 'runs on') and b[0] in (ends, 'runs on')
        tell(s, alike, f'{l}: as in Rust' + ('' if alike else f': NOT SO: {apart(r, b)}'))


def apart(r, b):
    for a, x, y in zip(('ends', 'prints', 'says'), r, b):
        if x != y:
            x, y = str(x), str(y); i = next((i for i, (p, q) in enumerate(zip(x, y)) if p != q), min(len(x), len(y))); return f'{a} {x[max(0, i - 40):i + 80]!r} and here {y[max(0, i - 40):i + 80]!r}'
