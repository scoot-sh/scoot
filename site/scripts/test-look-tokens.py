#!/usr/bin/env python3
"""Tests for look-tokens.py: the site's colors and shapes are the looks'.

    python3 site/scripts/test-look-tokens.py

Each test names the outcome it pins. The fixture tests run the generator
against a scratch copy of the three files it reads (the two flagship
looks and scootui's surface constants), never the checkout. Needs Python
3.11+ and nothing else, like the generator.
"""
import os
import re
import shutil
import subprocess
import sys
import tempfile
import tomllib
import unittest
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
SCRIPT = REPO / "site/scripts/look-tokens.py"
TOKENS = "site/static/look-tokens.css"
INPUTS = (
    "looks/afterglow/look.toml",
    "looks/linen/look.toml",
    "blood/scootui/draw/measure.blood",
)
ROLES = (
    "background", "foreground", "dim", "accent", "urgent", "surface", "hover",
    "focus", "border", "accent-fg", "selection", "selection-text", "match",
)


def run(*args, root=REPO):
    return subprocess.run(
        [sys.executable, str(SCRIPT), "--root", str(root), *args],
        capture_output=True, text=True,
    )


def blocks(css):
    """{selector: {var: value}} for each rule in the generated file."""
    out = {}
    for sel, body in re.findall(r"([^{}]+)\{([^{}]*)\}", re.sub(r"/\*.*?\*/", "", css, flags=re.S)):
        out[sel.strip()] = dict(re.findall(r"(--[\w-]+)\s*:\s*([^;]+);", body))
    return out


def theme(css, name):
    for sel, vars_ in blocks(css).items():
        if f"[data-theme='{name}']" in sel:
            return vars_
    raise AssertionError(f"no [data-theme='{name}'] block")


def lum(hex_):
    def ch(c):
        c /= 255
        return c / 12.92 if c <= 0.04045 else ((c + 0.055) / 1.055) ** 2.4
    h = hex_.strip().lstrip("#")
    r, g, b = (int(h[i:i + 2], 16) for i in (0, 2, 4))
    return 0.2126 * ch(r) + 0.7152 * ch(g) + 0.0722 * ch(b)


def contrast(a, b):
    la, lb = sorted((lum(a), lum(b)), reverse=True)
    return (la + 0.05) / (lb + 0.05)


class Scratch:
    """A copy of the generator's inputs and current output in a temp root."""

    def __enter__(self):
        self.dir = tempfile.TemporaryDirectory()
        self.root = Path(self.dir.name)
        for rel in (*INPUTS, TOKENS):
            dst = self.root / rel
            dst.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(REPO / rel, dst)
        return self

    def __exit__(self, *exc):
        self.dir.cleanup()

    def edit(self, rel, old, new):
        p = self.root / rel
        text = p.read_text()
        assert old in text, f"{old!r} not in {rel}"
        p.write_text(text.replace(old, new, 1))

    def tokens(self):
        return (self.root / TOKENS).read_text()


class TheTokenFileIsTheLooks(unittest.TestCase):
    def test_the_checked_in_token_file_is_current(self):
        r = run("--check")
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)

    def test_dark_tokens_are_afterglows_palette_and_light_tokens_are_linens(self):
        css = (REPO / TOKENS).read_text()
        for name, look in (("dark", "afterglow"), ("light", "linen")):
            pal = tomllib.loads((REPO / f"looks/{look}/look.toml").read_text())["palette"]
            vars_ = theme(css, name)
            for role in ROLES:
                with self.subTest(theme=name, role=role):
                    self.assertEqual(vars_[f"--scoot-{role}"].lower(), pal[role].lower())

    def test_the_look_radius_is_the_looks_window_radius(self):
        css = (REPO / TOKENS).read_text()
        for name, look in (("dark", "afterglow"), ("light", "linen")):
            radius = tomllib.loads((REPO / f"looks/{look}/look.toml").read_text())["shape"]["radius"]
            self.assertEqual(theme(css, name)["--scoot-radius-window"], f"{radius}px")

    def test_spacing_and_radii_are_scootuis_surface_constants(self):
        rs = (REPO / "blood/scootui/draw/measure.blood").read_text()
        consts = dict(re.findall(r"(?m)^pub const (\w+): i64 = (\d+)$", rs))
        root = next(v for s, v in blocks((REPO / TOKENS).read_text()).items() if s == ":root")
        for var, const in (
            ("--scoot-gap", "GAP"), ("--scoot-step", "STEP"), ("--scoot-pad", "PAD"),
            ("--scoot-pad-compact", "PAD_COMPACT"), ("--scoot-radius-surface", "RADIUS"),
            ("--scoot-radius-row", "ROW_RADIUS"), ("--scoot-radius-control", "CONTROL_RADIUS"),
        ):
            with self.subTest(var=var):
                self.assertEqual(root[var], f"{consts[const]}px")

    def test_each_theme_takes_its_own_looks_fonts(self):
        css = (REPO / TOKENS).read_text()
        for name, look in (("dark", "afterglow"), ("light", "linen")):
            fonts = tomllib.loads((REPO / f"looks/{look}/look.toml").read_text())["fonts"]
            vars_ = theme(css, name)
            with self.subTest(theme=name):
                self.assertTrue(vars_["--scoot-font-ui"].startswith(f"'{fonts['ui']}'"), vars_["--scoot-font-ui"])
                self.assertTrue(vars_["--scoot-font-mono"].startswith(f"'{fonts['mono']}'"), vars_["--scoot-font-mono"])

    def test_a_light_look_font_change_reaches_only_the_light_theme(self):
        with Scratch() as s:
            s.edit("looks/linen/look.toml", 'ui = "Inter"', 'ui = "Atkinson Hyperlegible"')
            self.assertEqual(run(root=s.root).returncode, 0)
            css = s.tokens()
            self.assertTrue(theme(css, "light")["--scoot-font-ui"].startswith("'Atkinson Hyperlegible'"))
            self.assertTrue(theme(css, "dark")["--scoot-font-ui"].startswith("'Inter'"))


class StaleIsLoud(unittest.TestCase):
    def test_a_changed_look_color_fails_the_check_naming_the_file(self):
        with Scratch() as s:
            s.edit("looks/afterglow/look.toml", 'accent = "#f2b35c"', 'accent = "#f2b35d"')
            r = run("--check", root=s.root)
            self.assertEqual(r.returncode, 1)
            self.assertIn(TOKENS, r.stdout + r.stderr)

    def test_regenerating_after_a_change_makes_the_check_pass(self):
        with Scratch() as s:
            s.edit("looks/linen/look.toml", 'accent = "#4b4588"', 'accent = "#4b4589"')
            self.assertEqual(run(root=s.root).returncode, 0)
            self.assertIn("#4b4589", s.tokens())
            r = run("--check", root=s.root)
            self.assertEqual(r.returncode, 0, r.stdout + r.stderr)

    def test_a_changed_surface_constant_fails_the_check(self):
        with Scratch() as s:
            s.edit("blood/scootui/draw/measure.blood", "pub const CONTROL_RADIUS: i64 = 7", "pub const CONTROL_RADIUS: i64 = 6")
            self.assertEqual(run("--check", root=s.root).returncode, 1)

    def test_a_hand_edit_to_the_token_file_fails_the_check(self):
        with Scratch() as s:
            (s.root / TOKENS).write_text(s.tokens().replace("--scoot-gap: 12px", "--scoot-gap: 10px"))
            self.assertEqual(run("--check", root=s.root).returncode, 1)


class BadInputIsRefused(unittest.TestCase):
    def assert_refused(self, s, needle):
        before = s.tokens()
        r = run(root=s.root)
        self.assertEqual(r.returncode, 1, r.stdout + r.stderr)
        self.assertIn(needle, r.stderr)
        self.assertEqual(s.tokens(), before, "a refused run must write nothing")

    def test_a_missing_look_is_refused(self):
        with Scratch() as s:
            (s.root / "looks/linen/look.toml").unlink()
            self.assert_refused(s, "linen")

    def test_a_dark_theme_from_a_light_look_is_refused(self):
        with Scratch() as s:
            s.edit("looks/afterglow/look.toml", 'polarity = "dark"', 'polarity = "light"')
            self.assert_refused(s, "polarity")

    def test_a_missing_surface_constant_is_refused(self):
        with Scratch() as s:
            s.edit("blood/scootui/draw/measure.blood", "pub const ROW_RADIUS: i64 = 8\n", "")
            self.assert_refused(s, "ROW_RADIUS")

    def test_secondary_text_under_aa_contrast_is_refused(self):
        with Scratch() as s:
            s.edit("looks/linen/look.toml", 'dim = "#6c6577"', 'dim = "#c8c2cc"')
            self.assert_refused(s, "contrast")

    def test_secondary_text_under_aa_on_an_aside_ground_is_refused(self):
        # A near-black blue hue darkens linen's note aside ground under dim.
        with Scratch() as s:
            text = (s.root / "looks/linen/look.toml").read_text()
            hues = tomllib.loads(text)["terminal"]["colors"]
            s.edit("looks/linen/look.toml", f'"{hues[4]}"', '"#000000"')
            self.assert_refused(s, "--site-color-blue-low")

    def test_secondary_text_under_aa_on_the_accent_ground_is_refused(self):
        # A black accent still reads as a link on paper, but its low tint
        # is too dark for dim text.
        with Scratch() as s:
            s.edit("looks/linen/look.toml", 'accent = "#4b4588"', 'accent = "#000000"')
            self.assert_refused(s, "--site-color-accent-low")

    def test_root_without_a_directory_is_refused_cleanly(self):
        r = subprocess.run([sys.executable, str(SCRIPT), "--root"], capture_output=True, text=True)
        self.assertEqual(r.returncode, 1, r.stdout + r.stderr)
        self.assertIn("--root", r.stderr)
        self.assertNotIn("Traceback", r.stderr)

    def test_an_unknown_argument_is_refused_cleanly(self):
        r = subprocess.run([sys.executable, str(SCRIPT), "--chek"], capture_output=True, text=True)
        self.assertEqual(r.returncode, 1, r.stdout + r.stderr)
        self.assertIn("--chek", r.stderr)
        self.assertNotIn("Traceback", r.stderr)

    def test_link_text_under_aa_contrast_is_refused(self):
        with Scratch() as s:
            s.edit("looks/afterglow/look.toml", 'accent = "#f2b35c"', 'accent = "#3a3440"')
            self.assert_refused(s, "contrast")


class TextIsReadable(unittest.TestCase):
    def test_text_meets_aa_on_every_ground_in_both_themes(self):
        css = (REPO / TOKENS).read_text()
        for name in ("dark", "light"):
            v = theme(css, name)
            # Secondary text (gray-3) never sits on an inline-code chip.
            pairs = [(t, g) for t in ("--site-color-white", "--site-color-gray-2", "--site-color-gray-3", "--site-color-text-accent")
                     for g in ("--site-color-black", "--site-color-gray-6", "--site-color-bg-nav")]
            pairs += [(t, "--site-color-bg-inline-code") for t in ("--site-color-white", "--site-color-gray-2", "--site-color-text-accent")]
            # Code hues on a code frame.
            pairs += [(f"--site-color-{h}-high", "--site-color-gray-6") for h in ("orange", "green", "blue", "purple", "red")]
            pairs += [(f"--site-color-{h}-high", f"--site-color-{h}-low") for h in ("orange", "green", "blue", "purple", "red")]
            # Body, secondary and link text inside an aside, a badge or a
            # card, and on the accent's low tint.
            pairs += [(t, g) for t in ("--site-color-white", "--site-color-gray-2", "--site-color-gray-3", "--site-color-text-accent")
                      for g in ("--site-color-accent-low", *(f"--site-color-{h}-low" for h in ("orange", "green", "blue", "purple", "red")))]
            for text, ground in pairs:
                with self.subTest(theme=name, text=text, ground=ground):
                    self.assertGreaterEqual(contrast(v[text], v[ground]), 4.5)
            with self.subTest(theme=name, pair="button"):
                self.assertGreaterEqual(contrast(v["--site-color-text-invert"], v["--site-color-bg-accent"]), 4.5)


# CSS Color 4's named colors. transparent, currentColor and inherit are
# allowed (they carry no hue of their own), so they are not listed.
NAMED_COLORS = frozenset("""
aliceblue antiquewhite aqua aquamarine azure beige bisque black
blanchedalmond blue blueviolet brown burlywood cadetblue chartreuse
chocolate coral cornflowerblue cornsilk crimson cyan darkblue darkcyan
darkgoldenrod darkgray darkgreen darkgrey darkkhaki darkmagenta
darkolivegreen darkorange darkorchid darkred darksalmon darkseagreen
darkslateblue darkslategray darkslategrey darkturquoise darkviolet deeppink
deepskyblue dimgray dimgrey dodgerblue firebrick floralwhite forestgreen
fuchsia gainsboro ghostwhite gold goldenrod gray green greenyellow grey
honeydew hotpink indianred indigo ivory khaki lavender lavenderblush
lawngreen lemonchiffon lightblue lightcoral lightcyan lightgoldenrodyellow
lightgray lightgreen lightgrey lightpink lightsalmon lightseagreen
lightskyblue lightslategray lightslategrey lightsteelblue lightyellow lime
limegreen linen magenta maroon mediumaquamarine mediumblue mediumorchid
mediumpurple mediumseagreen mediumslateblue mediumspringgreen
mediumturquoise mediumvioletred midnightblue mintcream mistyrose moccasin
navajowhite navy oldlace olive olivedrab orange orangered orchid
palegoldenrod palegreen paleturquoise palevioletred papayawhip peachpuff
peru pink plum powderblue purple rebeccapurple red rosybrown royalblue
saddlebrown salmon sandybrown seagreen seashell sienna silver skyblue
slateblue slategray slategrey snow springgreen steelblue tan teal thistle
tomato turquoise violet wheat white whitesmoke yellow yellowgreen
""".split())
COLOR_FUNCTION = re.compile(r"#[0-9a-fA-F]{3,8}\b|\b(?:rgb|rgba|hsl|hsla|hwb|lab|lch|oklab|oklch|color)\(", re.I)
# A declaration's value: after a `:`, up to the `;` or `}` that ends it.
# A selector's `:` (`a:hover {`) runs into its `{` first, so never matches.
DECL_VALUE = re.compile(r":([^;{}]*)(?=[;}])")
# A bare word in a value: not part of a longer name (`white-space`,
# `--site-color-white`) and not a function name.
WORD = re.compile(r"(?<![\w-])([a-zA-Z]+)(?![\w(-])")


def hand_written_colors(css):
    """[(line, text)] of each line in `css` that writes a color by hand
    (hex, a color function, or a CSS named color) without the marker
    "not a look color" on that line. Comments are ignored."""
    raw = css.splitlines()
    text = re.sub(r"/\*.*?\*/", lambda m: re.sub(r"[^\n]", " ", m.group(0)), css, flags=re.S)
    lines = set()
    for n, line in enumerate(text.splitlines(), 1):
        if COLOR_FUNCTION.search(line):
            lines.add(n)
    for m in DECL_VALUE.finditer(text):
        for w in WORD.finditer(m.group(1)):
            if w.group(1).lower() in NAMED_COLORS:
                lines.add(text.count("\n", 0, m.start(1) + w.start(1)) + 1)
    return [(n, raw[n - 1].strip()) for n in sorted(lines) if "not a look color" not in raw[n - 1]]


class TheSiteUsesOnlyTheTokens(unittest.TestCase):
    def test_site_css_has_no_hand_written_color_but_the_named_exceptions(self):
        found = hand_written_colors((REPO / "site/static/site.css").read_text())
        self.assertEqual(found, [], "site.css writes a color by hand: " + "; ".join(f"{n}: {t}" for n, t in found))

    def test_a_named_color_fails_the_gate(self):
        for planted in ("a { color: white; }", "a {\n  border: 1px solid RebeccaPurple;\n}", "a { background: linen }",
                        "a { outline: 2px solid red; }"):
            with self.subTest(css=planted):
                self.assertNotEqual(hand_written_colors(planted), [])

    def test_hex_and_color_functions_fail_the_gate(self):
        for planted in ("a { color: #fff; }", "a { color: rgb(0 0 0); }", "a { color: oklch(70% 0.1 30); }"):
            with self.subTest(css=planted):
                self.assertNotEqual(hand_written_colors(planted), [])

    def test_keywords_tokens_and_names_that_contain_a_color_pass_the_gate(self):
        css = """
a:hover span, .looks a { color: transparent; }
b { color: currentColor; background: inherit; white-space: nowrap; }
i { color: var(--site-color-white); border-color: var(--site-color-red-low); }
s { background-image: linear-gradient(to right, var(--site-color-bg-nav) 30%, transparent); }
u { background: color-mix(in srgb, var(--site-color-white) 22%, transparent); }
/* a comment may say white or #fff */
"""
        self.assertEqual(hand_written_colors(css), [])

    def test_a_marked_exception_passes_the_gate(self):
        self.assertEqual(hand_written_colors("a { background: black; /* not a look color: the logo */ }"), [])

    def test_site_css_uses_every_spacing_token(self):
        text = (REPO / "site/static/site.css").read_text()
        for var in ("--scoot-gap", "--scoot-step", "--scoot-pad", "--scoot-pad-compact"):
            with self.subTest(var=var):
                self.assertRegex(text, r"var\(" + re.escape(var) + r"\)")

    def test_asides_and_cards_pad_at_scootuis_surface_pad(self):
        text = re.sub(r"/\*.*?\*/", "", (REPO / "site/static/site.css").read_text(), flags=re.S)
        rules = re.findall(r"([^{}]+)\{([^{}]*)\}", text)
        for sel in (".callout", ".card", ".link-card"):
            with self.subTest(selector=sel):
                self.assertTrue(
                    any(re.search(re.escape(sel) + r"(?![\w-])", s) and "padding: var(--scoot-pad);" in b for s, b in rules),
                    f"no rule gives {sel} padding: var(--scoot-pad)",
                )

    def test_the_header_names_the_radius_each_surface_takes(self):
        text = (REPO / "site/static/site.css").read_text()
        header = text[: text.index("*/")]
        shape = " ".join(header[header.index("Shape:"):header.index("Type:")].split())
        window = shape[: shape.index("--scoot-radius-window")]
        window = window[window.rfind(";") + 1:]
        self.assertNotIn("asides", window)
        self.assertNotIn("cards", window)
        self.assertRegex(shape, r"asides[^;]*--scoot-radius-surface")

    def test_site_css_loads_after_redpens_styles_and_the_token_file(self):
        base = (REPO / "site/templates/base.html").read_text()
        self.assertEqual(re.findall(r'rel="stylesheet" href="([^"]+)"', base), ["/style.css", "/look-tokens.css", "/site.css"])

    def test_the_site_follows_the_visitors_theme_with_a_picker(self):
        vars_ = blocks((REPO / TOKENS).read_text())
        auto = next(v for s, v in vars_.items() if s.endswith(":root:not([data-theme='dark'])"))
        self.assertEqual(auto, vars_[":root[data-theme='light']"])
        header = (REPO / "site/templates/partials/header.html").read_text()
        self.assertEqual(re.findall(r'<option value="(\w+)">', header), ["auto", "dark", "light"])

    def test_every_code_hue_is_a_token(self):
        text = (REPO / "site/static/site.css").read_text()
        for var in ("tk", "ts", "tc", "tn", "ty", "tf", "tp", "to", "td", "tx"):
            with self.subTest(var=var):
                self.assertRegex(text, rf"--{var}: var\(--site-color-[\w-]+\);")


class TheBrowserChromeFollowsTheTheme(unittest.TestCase):
    def test_theme_color_is_afterglow_on_dark_and_linen_on_light(self):
        base = (REPO / "site/templates/base.html").read_text()
        self.assertEqual(base.count('name="theme-color"'), 2, "one theme-color per scheme")
        for scheme, look in (("dark", "afterglow"), ("light", "linen")):
            bg = tomllib.loads((REPO / f"looks/{look}/look.toml").read_text())["palette"]["background"]
            with self.subTest(scheme=scheme):
                self.assertIn(
                    f'<meta name="theme-color" content="{bg.lower()}" media="(prefers-color-scheme: {scheme})">', base,
                )


class CiRunsTheCheck(unittest.TestCase):
    def test_the_docs_site_job_runs_the_check_and_these_tests(self):
        ci = (REPO / ".github/workflows/ci.yml").read_text()
        job = ci[ci.index("\n  docs-site:"):]
        job = job[: job.index("\n  nix-check:")]
        self.assertIn("python3 site/scripts/look-tokens.py --check", job)
        self.assertIn("python3 site/scripts/test-look-tokens.py", job)

    def test_every_input_runs_the_docs_site_job(self):
        ci = (REPO / ".github/workflows/ci.yml").read_text()
        # Each pattern as an arm of its own line, so a longer path that
        # ends the same way (blood/scootlaunch/looks/*) never stands in.
        for pattern in ("looks/*)", "blood/scootui/draw/measure.blood)"):
            with self.subTest(pattern=pattern):
                hit = re.search(r"^\s+" + re.escape(pattern), ci, re.M)
                self.assertIsNotNone(hit, f"no arm {pattern} in ci.yml")
                arm = ci[hit.start():]
                arm = arm[: arm.index(";;")]
                self.assertIn("docs_site=true", arm)


if __name__ == "__main__":
    os.chdir(REPO)
    unittest.main(verbosity=1)
