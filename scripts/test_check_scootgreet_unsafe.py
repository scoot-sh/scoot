#!/usr/bin/env python3
"""Mutation tests for scripts/check-scootgreet-unsafe: every way of slipping
a second unsafe use into scootgreet must be refused, and the real tree
passes.

Each mutant is a copy of the crate (with the crates it builds on and the
root manifest and lock, so it builds offline) with one edit, checked by the gate, which
builds it. The bypasses a text scan missed are also built without the
gate, to show they compile under the crate's `deny(unsafe_code)`: the deny
alone does not stop them.

Needs cargo (run it in `nix develop` or `devenv shell`). The mutants build
in `<target dir>/unsafe-gate-mutants`. `SCOOTGREET_UNSAFE_GATE=<script>` runs
the same mutants against another gate, e.g. an older one.

Run: python3 scripts/test_check_scootgreet_unsafe.py
"""
import json
import os
import re
import shutil
import subprocess
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
GATE = Path(os.environ.get("SCOOTGREET_UNSAFE_GATE", ROOT / "scripts" / "check-scootgreet-unsafe"))
CRATE = ROOT / "crates" / "scootgreet"

# Its workspace dependencies, theirs, and their dev-dependencies: cargo
# reads every manifest.
BUILDS_ON = ("scoot-rt", "scootui", "scoot-look", "scootbg-mem", "scoot-core", "scoot-ipc")

# One real unsafe operation, for the mutants to hide.
OP = "unsafe { std::ptr::read(&0u8) }"
SNEAK = f"#[allow(unsafe_code)]\npub fn sneak() -> u8 {{ {OP} }}\n"


def target_dir():
    """A directory under the repository's target directory, for the mutants
    alone: they share build units with the real crate (same paths relative
    to their workspace), so building them in the gate's own directory could
    leave it holding a mutant's results for the real tree."""
    out = subprocess.run(
        ["cargo", "metadata", "--no-deps", "--format-version", "1", "--offline"],
        cwd=ROOT, capture_output=True, text=True, check=True).stdout
    return str(Path(json.loads(out)["target_directory"]) / "unsafe-gate-mutants")


ENV = dict(os.environ, CARGO_TARGET_DIR=target_dir())


def gate(crate, env=ENV):
    return subprocess.run([str(GATE), str(crate)], capture_output=True, text=True, env=env)


def workspace(tmp):
    """A workspace holding copies of scootgreet and the crates it builds
    on; returns the scootgreet copy. The root manifest's `[patch]` (a git
    fork they never reach) is dropped, so the build needs no fetch."""
    (tmp / "crates").mkdir()
    # Fresh mtimes (`shutil.copy`, not `copy2`): every copy has the same
    # paths relative to its workspace, so cargo gives them the same build
    # units, and a copied file older than the last mutant's build would
    # count as unchanged and replay that mutant's diagnostics.
    ignore = shutil.ignore_patterns("target", "corpus", "regressions")
    shutil.copytree(CRATE, tmp / "crates/scootgreet", ignore=ignore, copy_function=shutil.copy)
    # The others keep their times, so they are built once: no mutant edits
    # them.
    for name in BUILDS_ON:
        shutil.copytree(ROOT / "crates" / name, tmp / "crates" / name, ignore=ignore)
    shutil.copy(ROOT / "Cargo.lock", tmp / "Cargo.lock")
    manifest = (ROOT / "Cargo.toml").read_text()
    manifest = re.sub(r"(?ms)^\[patch\.[^\]]*\].*?(?=^\[|\Z)", "", manifest)
    (tmp / "Cargo.toml").write_text(manifest)
    return tmp / "crates/scootgreet"


def append(rel, text):
    def edit(crate):
        p = crate / rel
        p.write_text(p.read_text() + text)
    return edit


def add_mod(crate, decl):
    replace("src/main.rs", "\nmod answers;\n", f"\nmod answers;\n{decl}")(crate)


def replace(rel, old, new):
    def edit(crate):
        p = crate / rel
        text = p.read_text()
        assert old in text, f"{rel} lost {old!r}; update this mutant"
        p.write_text(text.replace(old, new))
    return edit


def outside_mod(crate):
    # A file outside the crate, pulled in by an absolute `#[path]`.
    outside = crate.parents[1] / "outside.rs"
    outside.write_text(SNEAK)
    add_mod(crate, f"#[path = {json.dumps(str(outside))}]\nmod outside;\n")


def outside_include(crate):
    outside = crate.parents[1] / "included.rs"
    outside.write_text(SNEAK)
    append("src/cli.rs", f"\ninclude!({json.dumps(str(outside))});\n")(crate)


def under_target(crate):
    # The text scan skipped any path with a `target` component.
    (crate / "src/target").mkdir()
    (crate / "src/target/mod.rs").write_text(SNEAK)
    add_mod(crate, "mod target;\n")


def symlinked_fd(crate):
    # fd.rs mounted a second time through a symlink, as `cli::fd`.
    (crate / "src/cli").mkdir(exist_ok=True)
    (crate / "src/cli/fd.rs").symlink_to("../fd.rs")
    append("src/cli.rs", "\n#[cfg(not(test))]\n#[allow(dead_code)]\nmod fd;\n")(crate)


def cfg_hidden(cfg):
    # Built only where `cfg` holds, which the gate's dev check is not:
    # release (`debug_assertions` off, `panic = "abort"`) or aarch64.
    return lambda crate: (
        append("src/cli.rs", f"\n#[cfg({cfg})]\n{SNEAK}")(crate),
        replace("src/main.rs", "fn main() {\n", f"fn main() {{\n    #[cfg({cfg})]\n    let _ = cli::sneak();\n")(crate))


RELEASE = "#[cfg(not(debug_assertions))]\n"


def outside(crate, name, text=SNEAK):
    """A file outside the crate, beside the workspace's crates/."""
    path = crate.parents[1] / name
    path.write_text(text)
    return json.dumps(str(path))


def include_by_alias(crate):
    path = outside(crate, "aliased.rs")
    append("src/cli.rs", f"\n{RELEASE}use std::include as inc;\n{RELEASE}inc!({path});\n")(crate)


def include_by_macro_ident(crate):
    path = outside(crate, "called.rs")
    append("src/cli.rs", "\nmacro_rules! call { ($m:ident, $f:literal) => { $m!($f); } }\n"
           f"{RELEASE}call!(include, {path});\n")(crate)


def path_by_macro_fragment(crate):
    add_mod(crate, '#[allow(unused_macros)]\nmacro_rules! mnt { ($a:meta) => { #[$a] #[allow(dead_code)] mod fd2; } }\n'
                   '#[cfg(not(test))]\nmnt!(path = "fd.rs");\n')


def bin_outside(crate):
    path = outside(crate, "extra.rs", f"#![allow(unsafe_code)]\nfn main() {{\n    {RELEASE}    let _ = {OP};\n}}\n")
    append("Cargo.toml", f'\n[[bin]]\nname = "extra"\npath = {path}\n')(crate)


def build_script_outside(crate):
    path = outside(crate, "build.rs", f"#[allow(unsafe_code)]\nfn main() {{\n    {RELEASE}    let _ = {OP};\n}}\n")
    replace("Cargo.toml", "publish = false\n", f"publish = false\nbuild = {path}\n")(crate)


def fuzz_dir_module(crate):
    # The fuzz workspace was skipped; a build script can mount a module
    # from it.
    (crate / "build.rs").write_text(f"fn main() {{}}\n{RELEASE}mod fuzz;\n")
    (crate / "fuzz/mod.rs").write_text(SNEAK)


def include_str_outside(crate):
    path = outside(crate, "data.txt", "data")
    append("src/cli.rs", f"\npub const DATA: &str = include_str!({path});\n")(crate)


def bin_from_text_file(crate):
    (crate / "src/extra.txt").write_text(
        f"#![allow(unsafe_code)]\nfn main() {{\n    {RELEASE}    let _ = {OP};\n}}\n")
    append("Cargo.toml", '\n[[bin]]\nname = "extra"\npath = "src/extra.txt"\n')(crate)


def build_script_from_text_file(crate):
    (crate / "build.txt").write_text(f"#[allow(unsafe_code)]\nfn main() {{\n    {RELEASE}    let _ = {OP};\n}}\n")
    replace("Cargo.toml", "publish = false\n", 'publish = false\nbuild = "build.txt"\n')(crate)


def edition_2021_bin(crate):
    # Edition 2021 takes `#[no_mangle]` with no `unsafe` keyword.
    (crate / "src/bin").mkdir()
    (crate / "src/bin/x.rs").write_text(f'fn main() {{}}\n{RELEASE}#[no_mangle]\npub extern "C" fn keep() {{}}\n')
    append("Cargo.toml", '\n[[bin]]\nname = "x"\npath = "src/bin/x.rs"\nedition = "2021"\n')(crate)


def build_script_module_in_fuzz(crate):
    # Harmless itself: only the build script's dep-info shows it.
    (crate / "build.rs").write_text("mod fuzz;\nfn main() {}\n")
    (crate / "fuzz/mod.rs").write_text("pub fn f() {}\n")


def build_script(crate):
    (crate / "build.rs").write_text(f"#[allow(unsafe_code)]\nfn main() {{ let _ = {OP}; }}\n")



def generated_release_module(crate):
    # The build script writes a release-only module the dev check never
    # compiles and the source scan, run before any build, never reads.
    (crate / "build.rs").write_text(
        "fn main() {\n"
        '    if std::env::var("PROFILE").as_deref() == Ok("release") {\n'
        f'        std::fs::write("src/generated.rs", {json.dumps("#![allow(unsafe_code)]" + chr(10) + SNEAK)}).unwrap();\n'
        "    }\n}\n")
    add_mod(crate, f"{RELEASE}mod generated;\n")
    replace("src/main.rs", "fn main() {\n", f"fn main() {{\n    {RELEASE}    let _ = generated::sneak();\n")(crate)


def native_constructor(crate):
    # C that runs before main, linked in release; no Rust `unsafe` at all.
    (crate / "native").mkdir()
    (crate / "native/ctor.c").write_text(
        "#include <unistd.h>\n"
        '__attribute__((constructor)) static void c(void) { write(2, "CTOR\\n", 5); }\n')
    (crate / "build.rs").write_text(
        "use std::process::Command;\n"
        "fn main() {\n"
        '    if std::env::var("PROFILE").as_deref() != Ok("release") { return; }\n'
        '    let o = format!("{}/ctor.o", std::env::var("OUT_DIR").unwrap());\n'
        '    assert!(Command::new("cc").args(["-c", "native/ctor.c", "-o", &o]).status().unwrap().success());\n'
        '    println!("cargo:rustc-link-arg={o}");\n'
        "}\n")


def build_script_by_key(crate):
    # Named by the manifest, not build.rs, so only the key and cargo's own
    # view show it.
    (crate / "setup.rs").write_text('fn main() { println!("cargo:rustc-link-arg=-Wl,--no-as-needed"); }\n')
    replace("Cargo.toml", "publish = false\n", 'publish = false\nbuild = "setup.rs"\n')(crate)


def build_rs_switched_off(crate):
    # Harmless while `build = false`; one manifest edit away from running.
    (crate / "build.rs").write_text("fn main() {}\n")
    replace("Cargo.toml", "publish = false\n", "publish = false\nbuild = false\n")(crate)


def build_rs_below(crate):
    # A build.rs a [[bin]] or a later `build =` could pick up.
    (crate / "src/tool").mkdir()
    (crate / "src/tool/build.rs").write_text("fn main() {}\n")


# A build script, however it gets in, with every message the gate must give.
BUILD_SCRIPT = "a build script; scootgreet has none"
BUILD_SCRIPTS = [
    ("a build script that writes a release-only module", generated_release_module,
     ["build.rs: " + BUILD_SCRIPT, "target `build-script-build`: " + BUILD_SCRIPT,
      "a build script ran for scootgreet"]),
    ("a build script that links a native constructor in release", native_constructor,
     ["build.rs: " + BUILD_SCRIPT, "target `build-script-build`: " + BUILD_SCRIPT,
      "a build script ran for scootgreet"]),
    ("a build script named by the manifest's build key", build_script_by_key,
     ["Cargo.toml sets `build`", "target `build-script-setup`: " + BUILD_SCRIPT,
      "a build script ran for scootgreet"]),
    ("build.rs with build = false", build_rs_switched_off,
     ["build.rs: " + BUILD_SCRIPT, "Cargo.toml sets `build`"]),
    ("a build.rs below the crate root", build_rs_below, ["src/tool/build.rs: " + BUILD_SCRIPT]),
]

# Runs rustc, then deletes the dep-info of scootgreet's own compilations,
# so the gate cannot find what they read. Cargo skips a missing one.
DROP_DEP_INFO = """\
import subprocess, sys
from pathlib import Path
args = sys.argv[2:]
rc = subprocess.run(sys.argv[1:]).returncode
def arg(flag):
    return args[args.index(flag) + 1] if flag in args else None
extra = next((a.removeprefix("extra-filename=") for a in args if a.startswith("extra-filename=")), "")
if rc == 0 and arg("--crate-name") == "scootgreet" and arg("--out-dir"):
    Path(arg("--out-dir"), "scootgreet" + extra + ".d").unlink(missing_ok=True)
sys.exit(rc)
"""

# The bypasses a text scan missed, each compiling under the crate's deny,
# with the file the gate's error must name.
BYPASSES = [
    ("string literals that look like a block comment", "src/cli.rs", append(
        "src/cli.rs", f'\npub const OPEN: &str = "/*";\n{SNEAK}pub const CLOSE: &str = "*/";\n')),
    ("a string that looks like a line comment, then the unsafe", "src/cli.rs", append(
        "src/cli.rs",
        '\npub fn sneak() -> u8 { let _ = "//"; #[allow(unsafe_code)] unsafe { std::ptr::read(&0u8); } 0 }\n')),
    ("a macro that spells out the allow and the keyword", "src/cli.rs", append(
        "src/cli.rs",
        "\nmacro_rules! hide { ($l:ident, $k:ident) => { #[allow($l)] "
        "pub fn sneak() -> u8 { $k { std::ptr::read(&0u8) } } } }\nhide!(unsafe_code, unsafe);\n")),
    ("a #[path] module outside the crate", "outside.rs", outside_mod),
    ("include! of a file outside the crate", "included.rs", outside_include),
    ("a module under src/target/", "src/target/mod.rs", under_target),
]

# Every other way in, including the ones the text scan did catch.
OTHERS = [
    ("allow with another lint", append(
        "src/cli.rs", f"\n#[allow(unsafe_code, dead_code)]\nfn x() -> u8 {{ {OP} }}\n")),
    ("expect", append("src/cli.rs", f"\n#[expect(unsafe_code)]\nfn x() -> u8 {{ {OP} }}\n")),
    ("warn", append("src/cli.rs", f"\n#[warn(unsafe_code)]\nfn x() -> u8 {{ {OP} }}\n")),
    ("cfg_attr allow", append(
        "src/cli.rs", f"\n#[cfg_attr(all(), allow(unsafe_code))]\nfn x() -> u8 {{ {OP} }}\n")),
    ("cfg_attr inner allow", append(
        "src/answers.rs",
        f"\nmod m {{\n#![cfg_attr(all(), allow(unsafe_code))]\npub fn x() -> u8 {{ {OP} }}\n}}\n")),
    ("an allow split across lines", append(
        "src/cli.rs", f"\n#[rustfmt::skip]\n#[allow(\n    unsafe_code\n)]\nfn x() -> u8 {{ {OP} }}\n")),
    ("an unsafe block split across lines", append(
        "src/session.rs",
        "\n#[allow(unsafe_code)]\n#[rustfmt::skip]\nfn y() -> u8 { unsafe\n{ std::ptr::read(&0u8) } }\n")),
    ("an inner allow", append(
        "src/answers.rs", f"\nmod m {{\n#![allow(\n unsafe_code)]\npub fn x() -> u8 {{ {OP} }}\n}}\n")),
    ("a third unsafe block in src/fd.rs", append(
        "src/fd.rs", f"\n#[allow(unsafe_code)]\nfn y() -> u8 {{ {OP} }}\n")),
    ("an unsafe fn", append("src/session.rs", "\n#[allow(unsafe_code)]\nunsafe fn z() {}\n")),
    ("an unsafe impl", append(
        "src/session.rs", "\nstruct S;\n#[allow(unsafe_code)]\nunsafe impl Send for S {}\n")),
    ("no_mangle", append(
        "src/session.rs", "\n#[allow(unsafe_code)]\n#[unsafe(no_mangle)]\nfn exported() {}\n")),
    ("unit-test-only code", append(
        "src/cli.rs", f"\n#[cfg(test)]\n#[allow(unsafe_code)]\nfn x() -> u8 {{ {OP} }}\n")),
    ("an integration test", append(
        "tests/login.rs", f"\n#[allow(unsafe_code)]\nfn x() -> u8 {{ {OP} }}\n")),
    ("a build script", build_script),
    ("a known block's contents changed", replace(
        "src/fd.rs", "unsafe { OwnedFd::from_raw_fd(raw) }",
        "unsafe { OwnedFd::from_raw_fd(raw.saturating_add(0)) }")),
    ("a known block gone", replace(
        "src/fd.rs", "let borrowed = unsafe { BorrowedFd::borrow_raw(raw) };",
        "let borrowed = std::io::stdin();")),
    ("a known block moved into a macro in src/fd.rs", replace(
        "src/fd.rs", "Ok(unsafe { OwnedFd::from_raw_fd(raw) })",
        "macro_rules! adopt { ($e:expr) => { unsafe { $e } } }\n    Ok(adopt!(OwnedFd::from_raw_fd(raw)))")),
    ("unsafe only in release builds", cfg_hidden("not(debug_assertions)")),
    ("unsafe only with panic = abort", cfg_hidden('panic = "abort"')),
    ("unsafe only on aarch64", cfg_hidden('target_arch = "aarch64"')),
    ("a release-only block inside the allowed function", replace(
        "src/fd.rs", "    rustix::io::fcntl_getfd(borrowed)?;\n",
        f"    rustix::io::fcntl_getfd(borrowed)?;\n    #[cfg(not(debug_assertions))]\n    let _ = {OP};\n")),
    ("fd.rs mounted twice by #[path]", lambda crate: add_mod(
        crate, '#[cfg(not(test))]\n#[path = "fd.rs"]\n#[allow(dead_code)]\nmod fd2;\n')),
    ("fd.rs mounted twice by a cfg_attr path", lambda crate: add_mod(
        crate, '#[cfg(not(test))]\n#[cfg_attr(all(), path = "fd.rs")]\n#[allow(dead_code)]\nmod fd2;\n')),
    ("fd.rs mounted twice by a symlink", symlinked_fd),
    ("a known block's exact text from a macro, expanded twice", replace(
        "src/fd.rs", "    Ok(unsafe { OwnedFd::from_raw_fd(raw) })\n",
        "    macro_rules! adopt { () => { unsafe { OwnedFd::from_raw_fd(raw) } } }\n"
        "    let _twice = adopt!();\n    Ok(adopt!())\n")),
    ("include! through a use alias, release only", include_by_alias),
    ("include named by a macro argument, release only", include_by_macro_ident),
    ("fd.rs mounted twice by a path attribute from a macro fragment", path_by_macro_fragment),
    ("a [[bin]] target outside the crate", bin_outside),
    ("a build script outside the crate", build_script_outside),
    ("a module in the fuzz directory, from the build script", fuzz_dir_module),
    ("a file outside the crate read by include_str!", include_str_outside),
    ("a [[bin]] built from a .txt file", bin_from_text_file, "not a .rs file"),
    ("a build script built from a .txt file", build_script_from_text_file, "not a .rs file"),
    ("global_asm! in release-only code", append(
        "src/cli.rs", f'\n{RELEASE}std::arch::global_asm!(".globl scoot_x", "scoot_x: ret");\n'), "`global_asm!`"),
    ("#[no_mangle] in a release-only edition-2021 target", edition_2021_bin, "not 2024"),
    ("a build script module from the fuzz directory", build_script_module_in_fuzz, "reads fuzz/mod.rs"),
    ("a crate that does not build", append("src/cli.rs", "\nfn broken( {\n")),
    ("the manifest's deny", replace("Cargo.toml", 'unsafe_code = "deny"', 'unsafe_code = "warn"')),
    ("main.rs's deny", replace("src/main.rs", "#![deny(unsafe_code)]", "")),
]


class Gate(unittest.TestCase):
    def mutant(self, edit):
        tmp = Path(tempfile.mkdtemp(prefix="scootgreet-unsafe-"))
        self.addCleanup(shutil.rmtree, tmp)
        crate = workspace(tmp)
        edit(crate)
        return crate

    def test_the_tree_passes(self):
        run = gate(CRATE, env=os.environ)
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)

    def test_an_unchanged_copy_passes(self):
        run = gate(self.mutant(lambda crate: None))
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)

    def test_the_bypasses_compile_under_the_deny_and_are_refused(self):
        for name, where, edit in BYPASSES:
            with self.subTest(name):
                crate = self.mutant(edit)
                built = subprocess.run(
                    ["cargo", "check", "--offline", "--quiet", "--all-targets",
                     "--manifest-path", str(crate / "Cargo.toml")],
                    capture_output=True, text=True, env=ENV)
                self.assertEqual(built.returncode, 0, f"{name}: should compile under the deny\n{built.stderr}")
                run = gate(crate)
                self.assertNotEqual(run.returncode, 0, f"{name}: passed the gate\n{run.stdout}")
                self.assertIn(where, run.stdout, f"{name}: the error should name {where}")

    def test_a_known_text_from_a_macro_is_refused_as_an_expansion(self):
        # Only the compiler count's macro-expansion guard tells this from
        # the real block, whatever the source scan also says.
        run = gate(self.mutant({o[0]: o[1] for o in OTHERS}["a known block's exact text from a macro, expanded twice"]))
        self.assertNotEqual(run.returncode, 0)
        self.assertIn("(from a macro expansion): `unsafe { OwnedFd::from_raw_fd(raw) }`", run.stdout)

    def test_every_other_way_in_is_refused(self):
        for name, edit, *expect in OTHERS:
            with self.subTest(name):
                run = gate(self.mutant(edit))
                self.assertNotEqual(run.returncode, 0, f"{name}: passed the gate\n{run.stdout}")
                for text in expect:
                    self.assertIn(text, run.stdout, f"{name}: the error should say {text!r}")


    def test_a_build_script_is_refused_however_it_gets_in(self):
        for name, edit, expect in BUILD_SCRIPTS:
            with self.subTest(name):
                run = gate(self.mutant(edit))
                self.assertNotEqual(run.returncode, 0, f"{name}: passed the gate\n{run.stdout}")
                for text in expect:
                    self.assertIn(text, run.stdout, f"{name}: the error should say {text!r}")

    def test_a_compilation_with_no_dep_info_is_refused(self):
        crate = self.mutant(lambda crate: None)
        wrapper = crate.parents[1] / "drop_dep_info.py"
        wrapper.write_text(f"#!{shutil.which('python3')} -I\n{DROP_DEP_INFO}")
        wrapper.chmod(0o755)
        # Its own target directory: the units it leaves with no dep-info
        # must not be replayed for another mutant.
        env = dict(ENV, CARGO_TARGET_DIR=ENV["CARGO_TARGET_DIR"] + "-no-dep-info",
                   RUSTC_WRAPPER=str(wrapper))
        run = gate(crate, env=env)
        self.assertNotEqual(run.returncode, 0, f"passed the gate\n{run.stdout}")
        self.assertIn("target `scootgreet`: no dep-info found, so what it read is unchecked", run.stdout)


if __name__ == "__main__":
    unittest.main()
