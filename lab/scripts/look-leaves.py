#!/usr/bin/env python3
"""The shipped looks' app files, derived from each look.toml.

For every look in ../../looks/ (or the names given), writes its terminal
static leaves (looks/<name>/apps/: helix.toml, nvim.lua, btop.theme,
starship.toml) and the app files the Nix theme installs from its example
desktop (docs/examples/<name>/: foot.ini, starship.toml, helix/, btop/,
regreet.css), all from the palette roles and the sixteen terminal hues.
foot.ini keeps the example's own font, padding and alpha.

    python3 lab/scripts/look-leaves.py [--check] [--addons] [name ...]

--addons does the same for the add-on looks: addons/looks/<name>/apps/ and
addons/examples/<name>/ (looks that ship outside scoot's own, such as
evergreen, whose wallpaper is not free).

--check writes nothing and exits 1 naming every file that differs from
what it would write (tests/leaves.test.ts runs it). Edit a look's colors,
then run it without --check. Needs Python 3.11+ (tomllib), nothing else.
"""
import os
import sys
import tomllib

repo = os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", ".."))
check = "--check" in sys.argv[1:]
addons = "--addons" in sys.argv[1:]
looks_rel = "addons/looks" if addons else "looks"
examples_rel = "addons/examples" if addons else "docs/examples"
names = [a for a in sys.argv[1:] if not a.startswith("--")] or sorted(
    d for d in os.listdir(os.path.join(repo, looks_rel)) if os.path.isfile(os.path.join(repo, looks_rel, d, "look.toml"))
)

def rgb(h): h = h.lstrip('#'); return tuple(int(h[i:i+2], 16) for i in (0, 2, 4))
def hexc(c): return '#%02x%02x%02x' % tuple(max(0, min(255, round(v))) for v in c)
def mix(a, b, t):
    a, b = rgb(a), rgb(b)
    return hexc(tuple(x + (y - x) * t for x, y in zip(a, b)))


def roles(t):
    p = t['palette']; term = t['terminal']['colors']
    dark = t['polarity'] == 'dark'
    bg, fg = p['background'], p['foreground']
    # Syntax hues: the bright half reads on a dark field, the regular half on paper.
    o = 8 if dark else 0
    r = dict(
        ink=fg, slate=mix(fg, bg, 0.22), mist=p['dim'], paper=bg, blue=p['accent'],
        red=term[o + 1], green=term[o + 2], yellow=term[o + 3], purple=term[o + 5], teal=term[o + 6],
        surface=mix(bg, fg, 0.035), statusline=mix(bg, fg, 0.06), cursorline=mix(bg, fg, 0.05),
        selection=mix(bg, p['accent'], 0.22), guide=mix(bg, fg, 0.12),
        bluehue=term[o + 4], border=p.get('border', p['dim']), focus=p.get('focus', p['accent']),
        hover=p.get('hover', p['accent']), urgent=p['urgent'], dark=dark,
        sans=t['fonts']['sans'], radius=t.get('shape', {}).get('radius', 0),
        accent_fg=p.get('accent-fg', bg),
    )
    return r

def helix(name, title, r):
    return f'''# The "{name}" Helix theme: {title}'s palette, background left transparent
# for a translucent terminal. Derived from the look's palette roles.
# The look's apps/helix.toml static leaf.
"ui.background" = {{}}
"ui.text" = "ink"
"ui.text.focus" = {{ fg = "ink", modifiers = ["bold"] }}
"ui.linenr" = "mist"
"ui.linenr.selected" = {{ fg = "blue", modifiers = ["bold"] }}
"ui.cursor" = {{ fg = "paper", bg = "blue" }}
"ui.cursor.primary" = {{ fg = "paper", bg = "blue" }}
"ui.cursorline.primary" = {{ bg = "{r['cursorline']}" }}
"ui.selection" = {{ bg = "{r['selection']}" }}
"ui.statusline" = {{ fg = "ink", bg = "{r['statusline']}" }}
"ui.statusline.inactive" = {{ fg = "mist", bg = "{r['surface']}" }}
"ui.statusline.normal" = {{ fg = "paper", bg = "blue", modifiers = ["bold"] }}
"ui.statusline.insert" = {{ fg = "paper", bg = "green", modifiers = ["bold"] }}
"ui.statusline.select" = {{ fg = "paper", bg = "purple", modifiers = ["bold"] }}
"ui.virtual.indent-guide" = "{r['guide']}"
"ui.virtual.ruler" = {{ bg = "{r['surface']}" }}
"ui.menu" = {{ fg = "ink", bg = "{r['surface']}" }}
"ui.menu.selected" = {{ fg = "paper", bg = "blue" }}
"ui.popup" = {{ bg = "{r['surface']}" }}
"ui.help" = {{ bg = "{r['surface']}" }}
"ui.window" = "mist"
keyword = {{ fg = "red", modifiers = ["bold"] }}
"keyword.control" = "red"
function = "blue"
"function.macro" = "teal"
type = "purple"
"type.builtin" = "purple"
constructor = "purple"
string = "green"
"constant.character" = "green"
constant = "yellow"
"constant.numeric" = "yellow"
"constant.builtin" = "yellow"
comment = {{ fg = "mist", modifiers = ["italic"] }}
variable = "ink"
"variable.parameter" = "teal"
"variable.other.member" = "ink"
operator = "red"
punctuation = "slate"
namespace = "teal"
attribute = "teal"
label = "purple"
special = "red"
"markup.heading" = {{ fg = "blue", modifiers = ["bold"] }}
"diagnostic.error" = {{ underline = {{ color = "red", style = "curl" }} }}
"diagnostic.warning" = {{ underline = {{ color = "yellow", style = "curl" }} }}
error = "red"
warning = "yellow"
info = "blue"
hint = "teal"
[palette]
ink = "{r['ink']}"
slate = "{r['slate']}"
mist = "{r['mist']}"
paper = "{r['paper']}"
blue = "{r['blue']}"
red = "{r['red']}"
green = "{r['green']}"
yellow = "{r['yellow']}"
purple = "{r['purple']}"
teal = "{r['teal']}"
'''

def nvim(name, desc, r, template):
    # The ginger-night colorscheme's body, re-pointed: only the color table
    # and the header change.
    head, rest = template.split('local c = {', 1)
    _, body = rest.split('}', 1)
    keys = ['ink', 'slate', 'mist', 'paper', 'blue', 'red', 'green', 'yellow', 'purple', 'teal']
    table = 'local c = {\n' + ''.join(f'  {k} = "{r[k]}",\n' for k in keys)
    table += f'  surface = "{r["surface"]}",\n  selection = "{r["selection"]}",\n  cursorline = "{r["cursorline"]}",\n  guide = "{r["guide"]}",\n'
    header = f'''-- The "{name}" Neovim colorscheme: {desc} The look's own
-- palette, matching its apps/helix.toml (same hues, same roles). MIT.
-- The look's apps/nvim.lua static leaf.'''
    old_header_end = head.index('\n\n')
    return header + head[old_header_end:] + table + '}' + body

def btop(name, title, r):
    T = lambda k, v: f'theme[{k}]="{v.upper() if v else ""}"\n'
    fg, dim, acc, yel = r['ink'], r['mist'], r['blue'], r['yellow']
    out = f'# The "{name}" btop theme: {title}\'s palette on a transparent background,\n# for a translucent terminal. The look\'s apps/btop.theme static leaf.\n'
    rows = [
        ('main_bg', ''), ('main_fg', fg), ('title', fg), ('hi_fg', acc), ('selected_bg', r['selection']),
        ('selected_fg', fg), ('inactive_fg', dim), ('graph_text', r['slate']), ('meter_bg', r['guide']),
        ('proc_misc', acc), ('cpu_box', dim), ('mem_box', dim), ('net_box', dim), ('proc_box', dim),
        ('div_line', r['border']),
        ('temp_start', r['teal']), ('temp_mid', acc), ('temp_end', yel),
        ('cpu_start', r['bluehue']), ('cpu_mid', acc), ('cpu_end', yel),
        ('free_start', r['green']), ('free_mid', mix(r['green'], fg, 0.3)), ('free_end', mix(r['green'], fg, 0.6)),
        ('cached_start', dim), ('cached_mid', mix(dim, fg, 0.4)), ('cached_end', r['slate']),
        ('available_start', r['bluehue']), ('available_mid', mix(r['bluehue'], fg, 0.3)), ('available_end', mix(r['bluehue'], fg, 0.6)),
        ('used_start', r['red']), ('used_mid', r['focus']), ('used_end', yel),
        ('download_start', dim), ('download_mid', acc), ('download_end', yel),
        ('upload_start', r['border']), ('upload_mid', mix(dim, fg, 0.4)), ('upload_end', fg),
        ('process_start', r['bluehue']), ('process_mid', acc), ('process_end', yel),
    ]
    return out + ''.join(T(k, v) for k, v in rows)

def starship(name, title, r):
    return f'''# The "{name}" prompt for starship, in {title}'s palette. The look's
# apps/starship.toml static leaf.
add_newline = false
format = "$directory$git_branch$nix_shell$cmd_duration$character"
[directory]
style = "bold {r['blue'].upper()}"
truncation_length = 3
[git_branch]
symbol = " "
style = "{r['purple'].upper()}"
format = "[$symbol$branch]($style) "
[nix_shell]
symbol = " "
style = "{r['teal'].upper()}"
format = "[$symbol]($style)"
[cmd_duration]
style = "{r['mist'].upper()}"
[character]
success_symbol = "[❯](bold {r['blue'].upper()})"
error_symbol = "[❯](bold {r['red'].upper()})"
'''

def foot(name, title, t, r, lab_foot):
    term = t['terminal']['colors']
    font = pad = alpha = None
    for line in lab_foot.splitlines():
        if line.startswith('font='): font = line[5:]
        if line.startswith('pad='): pad = line[4:]
        if line.startswith('alpha='): alpha = line[6:]
    s = f'''# The "{name}" look for foot: {title}'s terminal hues, size, padding and
# opacity. `alpha` is the window's opacity (1.0 is opaque). The font is a
# name, resolved through fontconfig. With the look applied, the look's own
# foot fragment carries the same colors.
#
#   foot --config {examples_rel}/{name}/foot.ini
#
[main]
dpi-aware=no
font={font}
pad={pad}
[cursor]
style=beam
[colors-dark]
alpha={alpha}
background={r['paper'][1:]}
foreground={r['ink'][1:]}
'''
    for i in range(8): s += f'regular{i}={term[i][1:]}\n'
    for i in range(8): s += f'bright{i}={term[i+8][1:]}\n'
    sel = t['palette'].get('selection', t['palette']['accent'])
    seltext = t['palette'].get('selection-text', t['palette'].get('accent-fg', r['paper']))
    s += f'selection-background={sel[1:]}\nselection-foreground={seltext[1:]}\n'
    return s

def helix_config(name):
    return f'''# The "{name}" Helix setup: relative line numbers, a cursor line, and the
# scoot-{name} theme beside it (transparent background, for a translucent terminal).
# Copy this file to ~/.config/helix/config.toml and themes/scoot-{name}.toml to
# ~/.config/helix/themes/scoot-{name}.toml.
theme = "scoot-{name}"
[editor]
line-number = "relative"
cursorline = true
bufferline = "never"
[editor.indent-guides]
render = true
character = "▏"
[editor.statusline]
left = ["mode", "file-name", "file-modification-indicator"]
right = ["position", "file-type"]
[editor.lsp]
enable = false
'''

def btop_conf(name):
    return f'''# The "{name}" btop setup: a transparent theme in the look's palette, for a
# translucent terminal. Copy this file to ~/.config/btop/btop.conf and
# btop/themes/{name}.theme to ~/.config/btop/themes/{name}.theme: `color_theme`
# below names that theme, so both copies have to land for the colors to follow.
theme_background = False
truecolor = True
color_theme = "{name}"
rounded_corners = True
graph_symbol = "braille"
shown_boxes = "cpu mem net"
update_ms = 1500
proc_tree = False
'''

def regreet(name, title, r):
    dark = r['dark']
    shadow = '0.35' if dark else '0.12'
    radius = min(r['radius'], 20) if r['radius'] else 0
    btn = min(radius, 10)
    return f'''/* The "{name}" look for ReGreet: {title}'s palette.
 * Pair it with `application_prefer_dark_theme = {"true" if dark else "false"}`.
 *
 * Copy this beside your NixOS configuration and point
 * `services.displayManager.regreet.extraCss` at it.
 *
 * The card rules scope to `frame.background`, not bare `frame`: ReGreet's
 * login card and its clock card both carry the `background` CSS class, while
 * the empty notification bar above Reboot/Power Off carries none. A bare
 * `label` rule inks button labels too, so the colored buttons below name
 * their labels explicitly.
 */
window {{
  font-family: "{r['sans']}";
}}
frame.background {{
  background-color: alpha({r['paper']}, 0.88);
  border-radius: {radius}px;
  padding: 20px 26px;
  box-shadow: 0 10px 32px alpha(#000000, {shadow});
  color: {r['ink']};
}}
frame.background > border {{
  border: none;
}}
label {{
  color: {r['ink']};
}}
button, entry, dropdown > button, combobox > box > button {{
  border-radius: {btn}px;
}}
entry, dropdown > button, combobox > box > button, button.image-button {{
  background: {r['statusline']};
  color: {r['ink']};
  border: 1px solid {r['border']};
}}
button.suggested-action {{
  background: {r['blue']};
  border: none;
  padding: 6px 18px;
}}
button.suggested-action label {{
  color: {r['accent_fg']};
}}
button.suggested-action:hover {{
  background: {r['hover']};
}}
button.destructive-action {{
  background: alpha({r['paper']}, 0.88);
  border: 2px solid alpha({r['urgent']}, 0.7);
  padding: 4px 16px;
}}
button.destructive-action label {{
  color: {r['urgent']};
}}
button.destructive-action:hover {{
  background: {r['urgent']};
}}
button.destructive-action:hover label {{
  color: {r['paper']};
}}
entry:focus-within {{
  outline-color: {r['focus']};
}}
'''

# The colorscheme's body is the same for every look: only its color table
# and header differ, so any shipped leaf is the template.
template = open(os.path.join(repo, "looks", "afterglow", "apps", "nvim.lua")).read()
differs = []
for name in names:
    look_dir = os.path.join(repo, looks_rel, name)
    ex = os.path.join(repo, examples_rel, name)
    t = tomllib.load(open(os.path.join(look_dir, 'look.toml'), 'rb'))
    r = roles(t)
    title = t['title']
    desc = t['description']
    if not check:
        os.makedirs(os.path.join(look_dir, 'apps'), exist_ok=True)
    def w(p, s):
        old = open(p).read() if os.path.exists(p) else None
        if old == s:
            return
        if check:
            differs.append(os.path.relpath(p, repo))
        else:
            open(p, 'w').write(s)
    w(os.path.join(look_dir, 'apps/helix.toml'), helix(name, title, r))
    w(os.path.join(look_dir, 'apps/nvim.lua'), nvim(name, desc, r, template))
    w(os.path.join(look_dir, 'apps/btop.theme'), btop(name, title, r))
    w(os.path.join(look_dir, 'apps/starship.toml'), starship(name, title, r))
    lab_foot = open(os.path.join(ex, 'foot.ini')).read()
    w(os.path.join(ex, 'foot.ini'), foot(name, title, t, r, lab_foot))
    if not check:
        os.makedirs(os.path.join(ex, 'helix/themes'), exist_ok=True)
    if not check:
        os.makedirs(os.path.join(ex, 'btop/themes'), exist_ok=True)
    w(os.path.join(ex, 'helix/config.toml'), helix_config(name))
    w(os.path.join(ex, f'helix/themes/scoot-{name}.toml'), helix(name, title, r).replace("# The look's apps/helix.toml static leaf.\n", f"# Copy to ~/.config/helix/themes/scoot-{name}.toml.\n"))
    w(os.path.join(ex, 'btop/btop.conf'), btop_conf(name))
    w(os.path.join(ex, f'btop/themes/{name}.theme'), btop(name, title, r))
    w(os.path.join(ex, 'starship.toml'), starship(name, title, r))
    w(os.path.join(ex, 'regreet.css'), regreet(name, title, r))

if differs:
    print("look-leaves: these files differ from what lab/scripts/look-leaves.py writes:", file=sys.stderr)
    for p in differs:
        print("  " + p, file=sys.stderr)
    print("run: python3 lab/scripts/look-leaves.py" + (" --addons" if addons else ""), file=sys.stderr)
    sys.exit(1)
