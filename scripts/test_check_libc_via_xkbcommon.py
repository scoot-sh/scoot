#!/usr/bin/env python3
"""Mutation tests for scripts/check-libc-via-xkbcommon: a first-party crate
that names the `libc` crate itself is refused however its manifest spells
it, and a tree that reaches libc only through xkbcommon passes.

Each case is a scratch workspace of path crates standing in for the real
ones (`libc`, `xkbcommon` on it, `scootui` on that, and the package on
`scootui`), with the gate copied beside it, so it builds nothing and
needs no network: `cargo tree` only reads the manifests.
`LIBC_GATE=<script>` runs the same cases against another gate, e.g. an
older one.

Run: python3 scripts/test_check_libc_via_xkbcommon.py
"""
import os
import shutil
import subprocess
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
GATE = Path(os.environ.get("LIBC_GATE", ROOT / "scripts" / "check-libc-via-xkbcommon"))
PACKAGE = "scootgreet"
LIBC = 'path = "../libc"'

# Every way a manifest can name libc directly, as the lines that do it.
SPELLINGS = {
    "plain": f"[dependencies]\nlibc = {{ {LIBC} }}\n",
    "indented": f"[dependencies]\n    libc = {{ {LIBC} }}\n",
    "quoted key": f'[dependencies]\n"libc" = {{ {LIBC} }}\n',
    "single-quoted key": f"[dependencies]\n'libc' = {{ {LIBC} }}\n",
    "renamed": f'[dependencies]\nsys = {{ package = "libc", {LIBC} }}\n',
    "renamed, single quotes": f"[dependencies]\nsys = {{ package = 'libc', {LIBC} }}\n",
    "dotted key": '[dependencies]\nlibc.path = "../libc"\n',
    "table": f"[dependencies.libc]\n{LIBC}\n",
    "quoted table": f"[dependencies.'libc']\n{LIBC}\n",
    "target table": f"[target.'cfg(unix)'.dependencies]\nlibc = {{ {LIBC} }}\n",
    "other target": f"[target.'cfg(windows)'.dependencies]\nlibc = {{ {LIBC} }}\n",
    "build": f"[build-dependencies]\nlibc = {{ {LIBC} }}\n",
    "dev": f"[dev-dependencies]\nlibc = {{ {LIBC} }}\n",
}


def crate(root, name, deps=""):
    path = root / "crates" / name
    (path / "src").mkdir(parents=True)
    (path / "src" / "lib.rs").write_text("")
    (path / "Cargo.toml").write_text(
        f'[package]\nname = "{name}"\nversion = "0.1.0"\nedition = "2021"\n\n{deps}')


def deps_of(dep, lines):
    """A manifest's dependency tables: `dep` by path, and `lines`, merged
    into `[dependencies]` when they start there."""
    head = f'[dependencies]\n{dep} = {{ path = "../{dep}" }}\n'
    if lines.startswith("[dependencies]\n"):
        return head + lines[len("[dependencies]\n"):]
    return head + "\n" + lines


def workspace(tmp, own=None):
    """The stand-in tree; `own` is `(crate, lines)`: lines added to that
    crate's manifest."""
    root = Path(tmp)
    (root / "scripts").mkdir()
    shutil.copy(GATE, root / "scripts" / "check-libc-via-xkbcommon")
    (root / "Cargo.toml").write_text('[workspace]\nmembers = ["crates/*"]\nresolver = "2"\n')
    extra = {"scootui": "", PACKAGE: ""}
    if own:
        extra[own[0]] = own[1]
    crate(root, "libc")
    crate(root, "xkbcommon", f"[dependencies]\nlibc = {{ {LIBC} }}\n")
    crate(root, "scootui", deps_of("xkbcommon", extra["scootui"]))
    crate(root, PACKAGE, deps_of("scootui", extra[PACKAGE]))
    return root


def gate(root, path=None):
    env = dict(os.environ, CARGO_NET_OFFLINE="true", CARGO_TARGET_DIR=str(root / "target"))
    if path:
        env["PATH"] = path
    return subprocess.run([str(root / "scripts" / "check-libc-via-xkbcommon"), PACKAGE],
                          cwd=root, capture_output=True, text=True, env=env)


class Gate(unittest.TestCase):
    def test_a_tree_reaching_libc_only_through_xkbcommon_passes(self):
        with tempfile.TemporaryDirectory() as tmp:
            out = gate(workspace(tmp))
            self.assertEqual(out.returncode, 0, out.stdout + out.stderr)
            self.assertIn("ok: the libc crate enters", out.stdout)

    def test_every_spelling_of_a_direct_libc_is_refused_in_either_crate(self):
        for who in (PACKAGE, "scootui"):
            for name, lines in SPELLINGS.items():
                with self.subTest(crate=who, spelling=name), tempfile.TemporaryDirectory() as tmp:
                    out = gate(workspace(tmp, (who, lines)))
                    self.assertEqual(out.returncode, 1, out.stdout + out.stderr)
                    self.assertIn("depends on the libc crate directly", out.stdout)
                    self.assertIn(who, out.stdout)

    def test_another_crate_on_libc_is_named(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = workspace(tmp)
            crate(root, "stray", f"[dependencies]\nlibc = {{ {LIBC} }}\n")
            manifest = root / "crates" / PACKAGE / "Cargo.toml"
            manifest.write_text(manifest.read_text() + 'stray = { path = "../stray" }\n')
            out = gate(root)
            self.assertEqual(out.returncode, 1, out.stdout + out.stderr)
            self.assertIn("stray", out.stdout)

    def test_a_cargo_tree_that_fails_for_either_crate_fails_the_gate(self):
        cargo = shutil.which("cargo")
        self.assertIsNotNone(cargo)
        for who in (PACKAGE, "scootui"):
            with self.subTest(crate=who), tempfile.TemporaryDirectory() as tmp:
                root = workspace(tmp)
                # A cargo that fails the direct-dependency query for `who`
                # alone, saying nothing on stdout.
                shim = root / "bin"
                shim.mkdir()
                (shim / "cargo").write_text(
                    "#!/usr/bin/env bash\n"
                    f'if [[ " $* " == *" --depth 1"* && " $* " == *" -p {who} "* ]]; then\n'
                    '    echo "error: failed to read the manifest" >&2; exit 101\n'
                    "fi\n"
                    f'exec {cargo} "$@"\n')
                (shim / "cargo").chmod(0o755)
                out = gate(root, f"{shim}:{os.environ['PATH']}")
                self.assertNotEqual(out.returncode, 0, out.stdout + out.stderr)
                self.assertNotIn("ok:", out.stdout)


if __name__ == "__main__":
    unittest.main()
