"""What the pages of msg/ and scoot/protocols.md state: each request taken, each field there in what comes back,
each protocol in its version, and each limit met just where the page puts it."""
import concurrent.futures, json, os, re, socket, time
import effects, read

# A request of the table with what stands for its words, on a desk with two windows. None: said elsewhere.
WORDS = [(r'lock \[--wait\]', ['lock']), (r'output-power ID\|all on\|off', ['output-power all off', 'output-power all on', 'output-power 1 off', 'output-power 1 on']), (r'output-scale ID\|NAME SCALE\|reset', ['output-scale 1 2', 'output-scale headless reset']),
         (r'action ACTION \[ARGUMENT...\]', ['action focus-column left']), ('look-apply NAME', None), ('shortcut-register .*', ['shortcut-register org.a three --trigger super+x --description Words']), ('shortcut-unregister .*', ['shortcut-unregister org.a two']),
         ('shortcut-bind .*', ['shortcut-bind org.a one super+F9', 'shortcut-bind org.a one reset']), ('toast .*', ['toast volume --value 40 --max 100 --muted', 'toast mine Some words']), ('pointer move X Y', ['pointer move 30 40']),
         ('pointer click .*', ['pointer click 30 40', 'pointer click 30 40 right']), ('pointer button .*', ['pointer button left press', 'pointer button left release']), ('pointer scroll DX DY', ['pointer scroll 0 15']), ('key COMBO', ['key shift+a']), ('type TEXT', ['type words']),
         (r'subscribe \[EVENT...\]', None), (r'screenshot .*', ['screenshot --output 1 --no-cursor --out /dev/null'])]
# The interface of a protocol whose name is not the protocol's.
FACES = {'xdg-shell': 'xdg_wm_base', 'xdg-dialog-v1': 'xdg_wm_dialog_v1', 'xdg-decoration-v1': 'zxdg_decoration_manager_v1', 'wlr-layer-shell-v1': 'zwlr_layer_shell_v1', 'ext-workspace-v1': 'ext_workspace_manager_v1', 'ext-image-copy-capture-v1': 'ext_image_copy_capture_manager_v1',
         'ext-image-capture-source-v1': 'ext_output_image_capture_source_manager_v1', 'ext-session-lock-v1': 'ext_session_lock_manager_v1', 'ext-idle-notify-v1': 'ext_idle_notifier_v1', 'idle-inhibit-v1': 'zwp_idle_inhibit_manager_v1', 'wlr-foreign-toplevel-management-v1': 'zwlr_foreign_toplevel_manager_v1',
         'wlr-output-management-v1': 'zwlr_output_manager_v1', 'wlr-output-power-management-v1': 'zwlr_output_power_manager_v1', 'wlr-data-control-v1': 'zwlr_data_control_manager_v1', 'ext-data-control-v1': 'ext_data_control_manager_v1', 'primary-selection-v1': 'zwp_primary_selection_device_manager_v1',
         'wlr-gamma-control-v1': 'zwlr_gamma_control_manager_v1', 'wp-cursor-shape-v1': 'wp_cursor_shape_manager_v1', 'xdg-toplevel-icon-v1': 'xdg_toplevel_icon_manager_v1', 'text-input-v3': 'zwp_text_input_manager_v3', 'input-method-v2': 'zwp_input_method_manager_v2',
         'wp-fractional-scale-v1': 'wp_fractional_scale_manager_v1', 'wp-single-pixel-buffer-v1': 'wp_single_pixel_buffer_manager_v1', 'relative-pointer-v1': 'zwp_relative_pointer_manager_v1', 'pointer-constraints-v1': 'zwp_pointer_constraints_v1', 'tablet-v2': 'zwp_tablet_manager_v2',
         'wp-presentation-time': 'wp_presentation', 'wp-alpha-modifier-v1': 'wp_alpha_modifier_v1', 'wp-content-type-v1': 'wp_content_type_manager_v1', 'linux-drm-syncobj-v1': 'wp_linux_drm_syncobj_manager_v1'}
NOT_OFFERED = {'linux-drm-syncobj-v1': 'only on a card: card/', 'xwayland_shell_v1': 'offered to Xwayland alone: compositor/xwayland-scenes.sh', 'zwp_xwayland_keyboard_grab_manager_v1': 'offered to Xwayland alone: compositor/xwayland-scenes.sh'}
OPEN = '[virtual_input]\nenabled = true\n[gestures]\nclient_gestures = true\n[lock]\ncommand = ["true"]\n'


class Ear:
    """Hears every kind of event."""
    def __init__(self, w, kinds):
        self.s = socket.socket(socket.AF_UNIX); self.s.settimeout(0.3); self.s.connect(w.dir + '/s'); self.have = b''; self.s.sendall(json.dumps(dict(type='subscribe', events=kinds)).encode() + b'\n')
    def heard(self):
        try:
            while got := self.s.recv(65536): self.have += got
        except OSError: pass
        return [json.loads(l) for l in self.have.split(b'\n')[:-1]]


def paths(x, at=''):
    """The names in an answer, those in a list by the name of the list: windows.id."""
    if isinstance(x, dict): return {p for k, v in x.items() for p in {at + k} | paths(v, at + k + '.')}
    return {p for v in x for p in paths(v, at)} if isinstance(x, list) else set()


KINDS = ['output', 'keyboard', 'workspace', 'lock', 'look', 'global_shortcut', 'columns', 'switcher', 'accessibility', 'toast']


def talk(w):
    """Everything that can be asked, and everything that is told meanwhile: {name: the names in it}."""
    w.found = found = {}; ear = Ear(w, KINDS)
    def take(name, x): found.setdefault(name, set()).update(paths(x))
    c = w.client('a'); s = c.window('one'); c.window('two'); f = c.window('low', size=(200, 100)); w.act('toggle-floating'); w.still()
    for name in ('outputs', 'windows', 'keyboard', 'locked', 'binds', 'switcher', 'looks', 'version', 'shortcuts', 'layout'):
        r = w.ask(type=name); take(name, r); take('ok', r)
    w.ask(type='shortcut_register', app_id='org.a', shortcut_id='one', trigger='super+x', description='Words'); w.ask(type='shortcut_bind', app_id='org.a', shortcut_id='one', combo='super+F9'); w.ask(type='key', keys='super+F9'); take('shortcuts', w.ask(type='shortcuts'))
    w.act('switcher', 'next'); take('switcher', w.ask(type='switcher')); w.act('switcher', 'commit'); w.ask(type='toast', source='volume', value=40, max=100, muted=True); w.act('move-window-to-workspace', 'down')
    open(w.dir + '/config/scoot/config.toml', 'a').write('[layout]\ngap = 3\n[accessibility]\nreduce-transparency = true\nreduce-motion = true\n'); r = w.ask(type='reload'); take('reload', r)
    c.gone or c.sync(); m = c.bind('ext_session_lock_manager_v1'); l = m.lock(); c.sync(); l.unlock_and_destroy(); c.sync()
    if hasattr(w, 'plug'): w.replug('+'); w.move(300, 300); w.replug('-')
    for e in ear.heard(): take(e['type'], e)
    w.note('heard', sorted(found))


def words(w):
    """Each request of the table."""
    w.took = {}; c = w.client('a'); c.window('one'); c.window('two')
    # A shortcut is there as long as the one who registered it.
    for id in ('one', 'two'): w.ask(type='shortcut_register', app_id='org.a', shortcut_id=id)
    for line in w.asks: w.took[line] = effects.run([w.scoot, 'msg', *line.split()], dict(os.environ, SCOOT_SOCKET=w.dir + '/s'))


def offered(w): w.has = {k: v[1] for k, v in w.client('a').globals.items()}


# (words of the row, the last that is taken, how one more ends, how to take N)
def pools(w, n):
    c = w.client('a'); shm = c.bind('wl_shm'); fd = os.memfd_create('p'); os.ftruncate(fd, 4096); [shm.create_pool(fd, 4096) for _ in range(n)]; return c
def buffers(w, n):
    c = w.client('a'); shm = c.bind('wl_shm'); fd = os.memfd_create('p'); os.ftruncate(fd, 4096); p = shm.create_pool(fd, 4096); [p.create_buffer(0, 4, 4, 16, 0) for _ in range(n)]; return c
def windows(w, n):
    c = w.client('a'); k, b = c.bind('wl_compositor'), c.bind('xdg_wm_base'); [b.get_xdg_surface(k.create_surface()).get_toplevel() for _ in range(n)]; return c
def popups(w, n):
    c = w.client('a'); s = c.window('one'); p = c.shell.create_positioner(); p.set_size(10, 10); p.set_anchor_rect(0, 0, 10, 10); [c.shell.get_xdg_surface(c.compositor.create_surface()).get_popup(s.xdg, p) for _ in range(n)]; return c
def big(w, n):
    c = w.client('a'); shm = c.bind('wl_shm'); fd = os.memfd_create('p'); os.ftruncate(fd, n); shm.create_pool(fd, n); return c
def planes(w, n):
    c = w.client('a'); d = c.bind('zwp_linux_dmabuf_v1'); fd = os.memfd_create('p'); os.ftruncate(fd, 4096)
    for i in range(n): d.create_params().add(fd, 0, 0, 16, 0, 0)
    return c
def lists(w, n):
    """Those over the limit are told that they are finished; nobody is cut off."""
    c = w.client('a'); [c.bind('ext_foreign_toplevel_list_v1') for _ in range(n)]; c.sync(); c.gone = c.gone or any('.finished(' in l for l in c.log); return c
def frames(w, n):
    c = w.client('a'); o = c.bind('wl_output'); src = c.bind('ext_output_image_capture_source_manager_v1').create_source(o); m = c.bind('ext_image_copy_capture_manager_v1')
    for _ in range(n): m.create_session(src, 0).create_frame()
    return c
LIMITS = [(r'pool. size', 512 << 20, big), (r'wl_shm_pool|wl_shm. pools', 128, pools), (r'wl_buffer', 512, buffers), (r'xdg_toplevel', 128, windows), (r'xdg_popup', 128, popups), (r'planes added', 32, planes), (r'list binds', 8, lists), (r'capture frame', 16, frames)]


def over(take, most):
    def scene(w):
        for n in (most, most + 1):
            c = take(w, n)
            try: c.sync()
            except OSError: c.gone = True
            w.note(f'{n}', 'refused' if c.gone else 'taken')
    return scene


def played(program, scene, config=OPEN, env={}, **more):
    """The world after a scene, ended."""
    w = effects.talk().World(program, config, getattr(scene, 'flags', ()), env); w.scoot = program
    for k, v in more.items(): setattr(w, k, v)
    try: scene(w)
    finally: w.end()
    return w


def requests(cell):
    line = re.sub(r'\\', '', read.codes(cell)[0])
    for p, lines in WORDS:
        if re.fullmatch(p, line): return lines
    return [l for l in dict.fromkeys((re.sub(r' \[.*?\]', '', line), re.sub(r'[\[\]]', '', line).replace(' N', ' 100').replace('--look --wait', '--wait')))]


def check(rust, blood, said, tell):
    effects.talk(); pool = concurrent.futures.ThreadPoolExecutor(6); both = lambda *a, **k: [pool.submit(played, p + '/scoot', *a, **k) for p in (rust, blood)]
    table = [(s, requests(s.key)) for s in said if s.page == 'msg/requests.md' and s.kind == 'row' and 'Request' in s.cells]
    talks = both(talk); plugged = pool.submit(played, blood + '/scoot', talk, env=dict(SCOOT_TEST_HOTPLUG='1')); has = both(offered); asked = both(words, asks=[l for _, ls in table for l in ls or []])
    limits = [(s, *l) for s in said if s.kind == 'row' and (s.page == 'msg/troubleshooting.md' or 'What one client holds' in s.cells) for l in LIMITS if re.search(l[0], s.key)]
    ends = {l[0]: both(over(l[2], l[1])) for l in LIMITS}
    r, b = (t.result().found for t in talks); p = plugged.result().found
    for s in said:
        if s.page in ('msg/requests.md', 'msg/events.md') and s.kind == 'row' and 'Field' in s.cells:
            for about in s.about or ['?']:
                name = about.split(' ')[0]; late = name in ('output_added', 'output_removed', 'output_restored')
                if name == 'output_changed': tell(s, None, 'only a host window or a monitor changes its mode: compositor/nested-compare.sh, card/'); continue
                if name not in (p if late else b): tell(s, False, f'nothing told {name}'); continue
                for field in read.codes(s.key):
                    at = lambda found: any(x.split('.')[-1] == field for x in found.get(name, ()))
                    good = at(p if late else b); tell(s, good, f'{name} has {field}' + ('' if good else ': NOT SO'), late or at(r))
    for s, ls in table:
        if ls is None: tell(s, None, 'asked in compositor_scenes.py and commands.py'); continue
        r1, b1 = (a.result().took for a in asked)
        for l in ls: tell(s, b1[l][0] == 0, f'msg {l}: ends with {b1[l][0]}' + ('' if b1[l][0] == 0 else ' ' + repr(b1[l][1][-120:])), r1[l][0] == 0)
    r, b = (h.result().has for h in has)
    for s in said:
        if s.page == 'scoot/protocols.md' and 'Protocol' in s.cells and 'Version' in s.cells:
            name = read.codes(s.key)[0]
            if name in NOT_OFFERED: tell(s, None, NOT_OFFERED[name]); continue
            face = FACES.get(name) or next((f for f in b if f in (name.replace('-', '_'), 'zwp_' + name.replace('-', '_'))), name.replace('-', '_')); want = int(s.cells['Version'])
            tell(s, b.get(face) == want, f'{name} is offered in version {b.get(face)}' + ('' if b.get(face) == want else f', NOT {want}'), r.get(face) == want)
    for s, which, most, _ in limits:
        r1, b1 = (e.result().lines[:2] for e in ends[which]); good = b1 == [f'{most}: taken', f'{most + 1}: refused']; tell(s, good, f'{s.key}: {b1}', r1 == b1)
        page = str(most if most < 1 << 20 else most >> 20); tell(s, page in ' '.join(list(s.cells.values())[1:2]), f'{s.key}: the page says {page}')
