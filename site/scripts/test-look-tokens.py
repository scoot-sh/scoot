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
TOKENS = "site/src/styles/look-tokens.css"
INPUTS = (
    "looks/afterglow/look.toml",
    "looks/linen/look.toml",
    "crates/scootui/src/surface.rs",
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
        rs = (REPO / "crates/scootui/src/surface.rs").read_text()
        consts = dict(re.findall(r"pub const (\w+): u\d+ = (\d+);", rs))
        root = next(v for s, v in blocks((REPO / TOKENS).read_text()).items() if s == ":root")
        for var, const in (
            ("--scoot-gap", "GAP"), ("--scoot-step", "STEP"), ("--scoot-pad", "PAD"),
            ("--scoot-pad-compact", "PAD_COMPACT"), ("--scoot-radius-surface", "RADIUS"),
            ("--scoot-radius-row", "ROW_RADIUS"), ("--scoot-radius-control", "CONTROL_RADIUS"),
        ):
            with self.subTest(var=var):
                self.assertEqual(root[var], f"{consts[const]}px")

    def test_the_fonts_are_the_looks_fonts(self):
        css = (REPO / TOKENS).read_text()
        root = next(v for s, v in blocks(css).items() if s == ":root")
        fonts = tomllib.loads((REPO / "looks/afterglow/look.toml").read_text())["fonts"]
        self.assertTrue(root["--scoot-font-ui"].startswith(f"'{fonts['ui']}'"), root["--scoot-font-ui"])
        self.assertTrue(root["--scoot-font-mono"].startswith(f"'{fonts['mono']}'"), root["--scoot-font-mono"])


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
            s.edit("crates/scootui/src/surface.rs", "pub const CONTROL_RADIUS: u32 = 7;", "pub const CONTROL_RADIUS: u32 = 6;")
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
            s.edit("crates/scootui/src/surface.rs", "pub const ROW_RADIUS: u32 = 8;", "")
            self.assert_refused(s, "ROW_RADIUS")

    def test_secondary_text_under_aa_contrast_is_refused(self):
        with Scratch() as s:
            s.edit("looks/linen/look.toml", 'dim = "#6c6577"', 'dim = "#c8c2cc"')
            self.assert_refused(s, "contrast")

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
            pairs = [(t, g) for t in ("--sl-color-white", "--sl-color-gray-2", "--sl-color-gray-3", "--sl-color-text-accent")
                     for g in ("--sl-color-black", "--sl-color-gray-6", "--sl-color-bg-nav")]
            pairs += [(t, "--sl-color-bg-inline-code") for t in ("--sl-color-white", "--sl-color-gray-2", "--sl-color-text-accent")]
            pairs += [(f"--sl-color-{h}-high", f"--sl-color-{h}-low") for h in ("orange", "green", "blue", "purple", "red")]
            for text, ground in pairs:
                with self.subTest(theme=name, text=text, ground=ground):
                    self.assertGreaterEqual(contrast(v[text], v[ground]), 4.5)
            with self.subTest(theme=name, pair="button"):
                self.assertGreaterEqual(contrast(v["--sl-color-text-invert"], v["--sl-color-bg-accent"]), 4.5)


class TheSiteUsesOnlyTheTokens(unittest.TestCase):
    COLOR = re.compile(r"#[0-9a-fA-F]{3,8}\b|\b(?:rgb|rgba|hsl|hsla|oklch)\(")

    def test_custom_css_has_no_hand_written_color_but_the_named_exceptions(self):
        text = (REPO / "site/src/styles/custom.css").read_text()
        text = re.sub(r"/\*.*?\*/", lambda m: "\n" * m.group(0).count("\n"), text, flags=re.S)
        raw = (REPO / "site/src/styles/custom.css").read_text().splitlines()
        for n, line in enumerate(text.splitlines(), 1):
            if self.COLOR.search(line):
                with self.subTest(line=n):
                    self.assertIn("not a look color", raw[n - 1], f"custom.css:{n}: {raw[n - 1].strip()}")

    def test_custom_css_loads_the_token_file(self):
        config = (REPO / "site/astro.config.mjs").read_text()
        self.assertRegex(config, r"customCss:\s*\[\s*'\./src/styles/look-tokens\.css',\s*'\./src/styles/custom\.css'")

    def test_the_site_follows_the_visitors_theme_with_a_picker(self):
        config = (REPO / "site/astro.config.mjs").read_text()
        self.assertNotIn("ThemeSelect:", config)
        self.assertNotIn("ThemeProvider:", config)
        self.assertFalse((REPO / "site/src/components/ThemeProvider.astro").exists())
        self.assertFalse((REPO / "site/src/components/ThemeSelect.astro").exists())

    def test_code_blocks_have_a_dark_and_a_light_theme(self):
        config = (REPO / "site/astro.config.mjs").read_text()
        self.assertRegex(config, r"themes:\s*\[\s*'starlight-dark',\s*'starlight-light'\s*\]")


class TheBrowserChromeIsTheDefaultLook(unittest.TestCase):
    def test_theme_color_is_afterglows_background(self):
        config = (REPO / "site/astro.config.mjs").read_text()
        bg = tomllib.loads((REPO / "looks/afterglow/look.toml").read_text())["palette"]["background"]
        self.assertRegex(config, r"name: 'theme-color', content: '" + re.escape(bg.lower()) + "'")


class CiRunsTheCheck(unittest.TestCase):
    def test_the_docs_site_job_runs_the_check_and_these_tests(self):
        ci = (REPO / ".github/workflows/ci.yml").read_text()
        job = ci[ci.index("\n  docs-site:"):]
        job = job[: job.index("\n  nix-check:")]
        self.assertIn("python3 site/scripts/look-tokens.py --check", job)
        self.assertIn("python3 site/scripts/test-look-tokens.py", job)

    def test_every_input_runs_the_docs_site_job(self):
        ci = (REPO / ".github/workflows/ci.yml").read_text()
        for pattern in ("looks/*)", "crates/scootui/src/surface.rs)"):
            with self.subTest(pattern=pattern):
                arm = ci[ci.index(pattern):]
                arm = arm[: arm.index(";;")]
                self.assertIn("docs_site=true", arm)


if __name__ == "__main__":
    os.chdir(REPO)
    unittest.main(verbosity=1)
