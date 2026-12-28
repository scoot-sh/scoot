#!/usr/bin/env python3
"""The docs site's colors, radii and spacing, generated from scoot's looks.

Writes site/src/styles/look-tokens.css from three files:

- looks/afterglow/look.toml, the default look: the site's dark theme;
- looks/linen/look.toml, the light flagship: the site's light theme;
- blood/scootui/draw/measure.blood: the spacing and radii every native
  surface shares (the lab's lab/src/tokens/surface.ts is its twin).

Each theme carries the look's thirteen palette roles as `--scoot-<role>`,
its window radius, its fonts, and Starlight's `--sl-color-*` variables
derived from them, so custom.css holds no color of its own. A derived text
color that reads under 4.5:1 (WCAG AA) on a ground it sits on (the page,
a surface, inline code, an aside, badge or card tint, the accent's tint)
is a refusal: fix the look or the derivation, not the site.

    python3 site/scripts/look-tokens.py [--check] [--root DIR]

--check writes nothing and exits 1 naming the file if it differs from what
this would write (CI's docs-site job runs it). Edit a look, then run this
without --check and commit the result. --root points it at another tree
(the tests use a scratch copy). Needs Python 3.11+ (tomllib), nothing else.
Any refusal exits 1 and writes nothing.
"""
import re
import sys
import tomllib
from pathlib import Path

OUT = "site/src/styles/look-tokens.css"
SURFACE = "blood/scootui/draw/measure.blood"
# (theme, look, the polarity it must have). The lab's flagships
# (lab/src/tokens/presets.ts FLAGSHIPS), afterglow first: the default look.
THEMES = (("dark", "afterglow", "dark"), ("light", "linen", "light"))
ROLES = (
    "background", "foreground", "dim", "accent", "urgent", "surface", "hover",
    "focus", "border", "accent-fg", "selection", "selection-text", "match",
)
# CSS variable -> measure.blood constant.
SURFACE_VARS = (
    ("--scoot-gap", "GAP"),
    ("--scoot-step", "STEP"),
    ("--scoot-pad", "PAD"),
    ("--scoot-pad-compact", "PAD_COMPACT"),
    ("--scoot-radius-surface", "RADIUS"),
    ("--scoot-radius-row", "ROW_RADIUS"),
    ("--scoot-radius-control", "CONTROL_RADIUS"),
)
AA = 4.5


class Refusal(Exception):
    pass


def rgb(h):
    h = h.lstrip("#")
    if not re.fullmatch(r"[0-9a-fA-F]{6}", h):
        raise Refusal(f"{h!r} is not a #rrggbb color")
    return tuple(int(h[i:i + 2], 16) for i in (0, 2, 4))


def hexc(c):
    return "#%02x%02x%02x" % tuple(max(0, min(255, round(v))) for v in c)


def mix(a, b, t):
    """`a` moved toward `b` by `t` in sRGB, as look-leaves.py mixes."""
    a, b = rgb(a), rgb(b)
    return hexc(tuple(x + (y - x) * t for x, y in zip(a, b)))


def luminance(h):
    def ch(c):
        c /= 255
        return c / 12.92 if c <= 0.04045 else ((c + 0.055) / 1.055) ** 2.4
    r, g, b = rgb(h)
    return 0.2126 * ch(r) + 0.7152 * ch(g) + 0.0722 * ch(b)


def contrast(a, b):
    la, lb = sorted((luminance(a), luminance(b)), reverse=True)
    return (la + 0.05) / (lb + 0.05)


def load_look(root, theme, name, polarity):
    path = root / "looks" / name / "look.toml"
    try:
        look = tomllib.loads(path.read_text())
    except FileNotFoundError:
        raise Refusal(f"{path}: the {theme} theme's look {name!r} is missing")
    except tomllib.TOMLDecodeError as e:
        raise Refusal(f"{path}: {e}")
    if look.get("polarity") != polarity:
        raise Refusal(
            f"{path}: the {theme} theme needs a {polarity} look, and {name}'s polarity is {look.get('polarity')!r}"
        )
    pal = look.get("palette", {})
    missing = [r for r in ROLES if r not in pal]
    if missing:
        raise Refusal(f"{path}: [palette] lacks {', '.join(missing)}")
    for r in ROLES:
        rgb(pal[r])
    term = look.get("terminal", {}).get("colors", [])
    if len(term) != 16:
        raise Refusal(f"{path}: [terminal] colors needs sixteen hues")
    radius = look.get("shape", {}).get("radius")
    if not isinstance(radius, int) or radius < 0:
        raise Refusal(f"{path}: [shape] radius must be a whole number of px")
    return look


def load_surface(root):
    path = root / SURFACE
    try:
        text = path.read_text()
    except FileNotFoundError:
        raise Refusal(f"{path}: missing")
    consts = dict(re.findall(r"^pub const (\w+): [iu]\d+ = (\d+)$", text, flags=re.M))
    out = {}
    for var, const in SURFACE_VARS:
        if const not in consts:
            raise Refusal(f"{path}: no `pub const {const}: i64 = N`")
        out[var] = f"{consts[const]}px"
    return out


def starlight(look, dark):
    """Starlight's color variables from a look's palette and terminal hues."""
    p = {r: look["palette"][r].lower() for r in ROLES}
    term = [c.lower() for c in look["terminal"]["colors"]]
    bg, fg, dim = p["background"], p["foreground"], p["dim"]
    v = {
        "--sl-color-white": fg,
        "--sl-color-gray-1": mix(fg, bg, 0.08),
        "--sl-color-gray-2": mix(fg, bg, 0.16),
        # Secondary text: the look's dim, nudged toward the ink so it
        # still reads at AA on the aside, badge and card tints below.
        "--sl-color-gray-3": mix(dim, fg, 0.2),
        "--sl-color-gray-4": mix(dim, bg, 0.4),
        "--sl-color-gray-5": p["border"],
        "--sl-color-gray-6": p["surface"],
        "--sl-color-gray-7": p["surface"],
        "--sl-color-black": bg,
        "--sl-color-accent-low": mix(bg, p["accent"], 0.18),
        "--sl-color-accent": p["accent"],
        "--sl-color-accent-high": p["hover"],
        "--sl-color-text": "var(--sl-color-gray-2)",
        "--sl-color-text-accent": p["accent"],
        "--sl-color-text-invert": p["accent-fg"],
        "--sl-color-bg": bg,
        "--sl-color-bg-nav": bg,
        "--sl-color-bg-sidebar": bg,
        "--sl-color-bg-inline-code": p["selection"],
        "--sl-color-bg-accent": p["accent"],
        "--sl-color-hairline-light": p["border"],
        "--sl-color-hairline": p["border"],
        "--sl-color-hairline-shade": bg if dark else p["border"],
        "--sl-color-backdrop-overlay": "rgb(%d %d %d / 0.66)" % rgb(bg),
    }
    # The aside and badge hues: the look's own terminal hues (the bright
    # half on a dark ground, the regular half on paper), urgent for danger.
    o = 8 if dark else 0
    hues = {
        "orange": term[o + 3],
        "green": term[o + 2],
        "blue": term[o + 4],
        "purple": term[o + 5],
        "red": p["urgent"],
    }
    for name, hue in hues.items():
        low = mix(bg, hue, 0.16)
        high = hue if dark else mix(hue, fg, 0.3)
        v[f"--sl-color-{name}-low"] = low
        v[f"--sl-color-{name}"] = hue
        v[f"--sl-color-{name}-high"] = high
    return v


TINTS = ("orange", "green", "blue", "purple", "red")
# (text, ground) pairs that must read at AA: body, secondary and link text
# on every ground they sit on (asides, badges and cards sit on the -low
# tints), the primary button, and each aside's title.
TEXT_ON = (
    (("--sl-color-white", "--sl-color-gray-2", "--sl-color-gray-3", "--sl-color-text-accent"),
     ("--sl-color-black", "--sl-color-gray-6", "--sl-color-bg-nav")),
    (("--sl-color-white", "--sl-color-gray-2", "--sl-color-text-accent"),
     ("--sl-color-bg-inline-code",)),
    (("--sl-color-accent-high",), ("--sl-color-black",)),
    (("--sl-color-text-invert",), ("--sl-color-bg-accent",)),
    (("--sl-color-white", "--sl-color-gray-2", "--sl-color-gray-3", "--sl-color-text-accent"),
     ("--sl-color-accent-low", *(f"--sl-color-{h}-low" for h in TINTS))),
) + tuple(((f"--sl-color-{h}-high",), (f"--sl-color-{h}-low",)) for h in TINTS)


def check_contrast(theme, name, v):
    for texts, grounds in TEXT_ON:
        for t in texts:
            for g in grounds:
                ratio = contrast(v[t], v[g])
                if ratio < AA:
                    raise Refusal(
                        f"looks/{name}/look.toml: {t} {v[t]} on {g} {v[g]} has contrast {ratio:.2f}:1, under {AA}:1 ({theme} theme)"
                    )


def font_vars(look):
    """A look's UI and mono faces, each with system fallbacks."""
    fonts = look.get("fonts", {})
    ui, mono = fonts.get("ui", "Inter"), fonts.get("mono", "JetBrains Mono")
    return {
        "--scoot-font-ui": f"'{ui}', '{ui} Variable', ui-sans-serif, system-ui, -apple-system, 'Segoe UI', Roboto, sans-serif",
        "--scoot-font-mono": f"'{mono}', ui-monospace, 'SF Mono', SFMono-Regular, Menlo, Consolas, monospace",
    }


def block(selector, decls):
    body = "".join(f"  {k}: {val};\n" for k, val in decls.items())
    return f"{selector} {{\n{body}}}\n"


def render(root):
    surface = load_surface(root)
    looks = [(theme, name, load_look(root, theme, name, pol)) for theme, name, pol in THEMES]
    parts = [
        "/* Generated by site/scripts/look-tokens.py: do not edit. Change the look\n"
        " * (looks/<name>/look.toml) or scootui's surface constants\n"
        f" * ({SURFACE}), then rerun the script. CI fails when this\n"
        " * file is stale.\n"
        " *\n"
        " * The dark theme is afterglow, the light theme linen. Unlayered, so these\n"
        " * beat Starlight's `@layer starlight.base` defaults. */\n",
        block(":root", surface),
    ]
    selectors = {
        "dark": ":root, :root[data-theme='dark'], ::backdrop",
        "light": ":root[data-theme='light'], [data-theme='light'] ::backdrop",
    }
    for theme, name, look in looks:
        decls = {f"--scoot-{r}": look["palette"][r].lower() for r in ROLES}
        decls["--scoot-radius-window"] = f"{look['shape']['radius']}px"
        decls.update(font_vars(look))
        sl = starlight(look, theme == "dark")
        check_contrast(theme, name, sl)
        decls.update(sl)
        parts.append(f"\n/* {theme}: {look.get('title', name)} (looks/{name}/look.toml) */\n")
        parts.append(block(selectors[theme], decls))
    return "".join(parts)


def parse_args(argv):
    """(check, root) from the command line, or a Refusal naming the fault."""
    check, root = False, Path(__file__).resolve().parents[2]
    args = iter(argv)
    for arg in args:
        if arg == "--check":
            check = True
        elif arg == "--root":
            value = next(args, None)
            if value is None or value.startswith("--"):
                raise Refusal("--root needs a directory")
            root = Path(value).resolve()
        else:
            raise Refusal(f"unknown argument {arg!r} (usage: look-tokens.py [--check] [--root DIR])")
    return check, root


def main(argv):
    try:
        check, root = parse_args(argv)
    except Refusal as e:
        print(f"look-tokens: {e}", file=sys.stderr)
        return 1
    try:
        css = render(root)
    except Refusal as e:
        print(f"look-tokens: {e}", file=sys.stderr)
        return 1
    out = root / OUT
    current = out.read_text() if out.exists() else None
    if check:
        if current != css:
            print(f"{OUT} is stale: run python3 site/scripts/look-tokens.py and commit it")
            return 1
        return 0
    if current != css:
        out.write_text(css)
        print(f"wrote {OUT}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
