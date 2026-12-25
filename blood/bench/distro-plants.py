#!/usr/bin/env python3
"""distro-plants.py: puts one bug at a time into a copy of what packages the
programs in Blood for Debian, Fedora and Arch, and asks its check to notice.

usage: distro-plants.py [--store FOLDER] [NAME..]   (STORE: see distro.sh)
  build plants end the Nix build; the others have to fail distro.sh in a clean
  Debian 12 or Fedora 43; "tests" ones fail the tests of a package in Blood
  (blood on PATH, else they are left out and said so).
Needs Python 3.11, and Nix on Linux with user namespaces. About 25 minutes.
"""
import os
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
NIX, CC = "nix/blood-distro.nix", "nix/blood-portable-cc.nix"
LATER, DAEMON = "blood/scoot-dbus/later.blood", "blood/scootnotify/daemon.blood"

PLANTS = [
    # What the build holds against the programs.
    ("a library linked to is not named", NIX, "scootbar = {\n      needs = [ from.xkbcommon ];", "scootbar = {\n      needs = [ ];", "build"),
    ("a library opened by name is not named", NIX, "        egl\n        gles\n", "        egl\n", "build"),
    ("PAM is not named", NIX, "        from.compose\n        from.pam\n", "        from.compose\n", "build"),
    ("the table of dead keys is not named", NIX, "        from.compose\n        from.pam\n", "        from.pam\n", "build"),
    ("the table of dead keys is in another package", NIX, 'deb = "libx11-data";', 'deb = "xkb-data";', "debian12"),
    ("a library nobody uses is named", NIX, "scootbg.wants = [ from.curl ];", "scootbg.wants = [ from.curl from.pam ];", "build"),
    ("a library's number is old", NIX, '"libinput.so.10"', '"libinput.so.9"', "build"),
    ("a program nobody starts is named", NIX, 'run = "curl";', 'run = "wget";', "build"),
    ("the programs ask for a newer glibc than is said", CC, 'glibc = "2.36";', 'glibc = "2.35";', "build"),
    ("the loader is another system's", CC, 'loader = "/lib/ld-linux-aarch64.so.1";', 'loader = "/lib64/ld-linux-aarch64.so.1";', "debian12"),
    ("a version suffix no package manager orders", NIX, 'suffix ? "",', 'suffix ? "-git",', "build"),
    # What only a system shows.
    ("a dependency Debian does not have", NIX, 'deb = "libxkbcommon0";', 'deb = "libxkbcommon1";', "debian12"),
    ("a recommendation Fedora does not have", NIX, 'rpm = "dejavu-sans-fonts";', 'rpm = "dejavu-fonts";', "fedora43"),
    ("no conflict with the Rust package", NIX, "conflicts = [ binary ];", "conflicts = [ ];", "debian12"),
    ("every password opens the lock", NIX, "@include common-auth", "auth required pam_permit.so", "debian12"),
    ("no password opens the lock", NIX, "auth     include system-auth", "auth     required pam_deny.so", "fedora43"),
    ("a user service is left out", NIX, '        (unit "${packaging}/deb/scootnotify.service")\n', "", "debian12"),
    ("the bus cannot start the notifications", NIX,
     '        (text "/usr/share/dbus-1/services/org.freedesktop.Notifications.service" "${packaging}/deb/org.freedesktop.Notifications.service")\n',
     "", "debian12"),
    ("scoot.service starts a placeholder", NIX, "sed 's|@SCOOT_BIN@|/usr/bin/scoot|g'", "cat", "debian12"),
    ("the licenses of what is compiled in are gone", NIX, "for text in ${toString licenses};", "for text in;", "debian12"),
    ("scootbg may be of another version", NIX, 'together = [ "scootbg" ];', "together = [ ];", "debian12"),
    ("the greeter's script cannot be started", NIX, '(program "/usr/bin/scootgreet-greeter" "made/greet-${format}/scootgreet-greeter")',
     '{ dst = "/usr/bin/scootgreet-greeter"; src = "made/greet-${format}/scootgreet-greeter"; file_info.mode = 420; }', "debian12"),
    ("the greeter's user is another system's", NIX, "--greeter-user _greetd", "--greeter-user greeter", "debian12"),
    ("purging leaves the greeter's folder", NIX, 'if [ "$1" = purge ]', 'if [ "$1" = purged ]', "debian12"),
    ("rpm keeps an empty folder", NIX, '([ (f.licenses package) ] ++', "([ ] ++", "fedora43"),
    ("the session starts a script that is not there", NIX, '        (program "/usr/bin/scoot-session" "${resources}/scoot-session")\n', "", "debian12"),
    # The first message to a daemon that the bus starts.
    ("the call that starts the notifications is dropped", DAEMON, "if e.what == .Call { l.conn.later(e) } else if", "if", "debian12"),
    ("calls put off never come", LATER, "    c.have = all.len()", "    c.have = 0", "tests"),
    ("what came after a call put off is lost", LATER, "    all.push_bytes(c.input.view_range(c.at, c.have))\n", "", "tests"),
    ("calls are put off without end", LATER, "> c.most {", "> c.most * 1000 {", "tests"),
]


def main():
    args = sys.argv[1:]
    store = None
    if args[:1] == ["--store"]:
        store, args = args[1], args[2:]
    plants = [p for p in PLANTS if not args or p[0] in args]
    if not plants:
        print("no such plant")
        return 2
    missed, left = [], []
    with tempfile.TemporaryDirectory() as tmp:
        copy = Path(tmp) / "copy"
        copy.mkdir()
        for name in ("nix", "packaging", "resources", "blood", "crates/scootgreet/scripts"):
            shutil.copytree(ROOT / name, copy / name, symlinks=True, ignore=shutil.ignore_patterns(".blood"))
        for name in ("LICENSE", "NOTICE", "Cargo.toml", "flake.nix", "flake.lock"):
            shutil.copy2(ROOT / name, copy / name)
        env = dict(os.environ, BLOOD_DB=f"{tmp}/db", **({"STORE": store} if store else {}))
        machine = {"aarch64": "arm64", "x86_64": "amd64"}[os.uname().machine]

        def run(command, limit, cwd=copy):
            try:
                done = subprocess.run(command, cwd=cwd, env=env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, timeout=limit)
            except subprocess.TimeoutExpired:
                return False, "it took too long"
            return done.returncode == 0, done.stdout

        def build():
            packages = (f'(builtins.getFlake "path:{ROOT}").inputs.nixpkgs.legacyPackages.${{builtins.currentSystem}}'
                        f'.callPackage {copy}/nix/blood-distro.nix {{ version = "0.9.0"; }}')
            return run(["nix", "build", "--impure", "--option", "accept-flake-config", "false", "--cores", "4",
                        "-L", "--out-link", f"{tmp}/packages", "--expr", f"({packages}).{machine}"], 1500)

        def passes(kind):
            """Whether it passes, and the first words of why not."""
            if kind == "tests":
                good, said = run(["blood", "test", ".", "--timeout", "60"], 900, copy / "blood" / "scoot-dbus")
                return good, next((l for l in said.splitlines() if l.lower().startswith(("fail", "refused"))), said[-200:])
            good, said = build()
            if not good:
                # Only the build's own words count, not a slip in this script.
                why = [l for l in said.splitlines() if "WRONG" in l or "is not +git" in l]
                if not why:
                    raise SystemExit("the build failed on its own:\n" + said[-3000:])
                return False, why[0]
            if kind == "build":
                return True, ""
            good, said = run(["blood/bench/distro.sh", f"{tmp}/packages", f"{tmp}/out", kind], 1200)
            # "the desktop" is said of a whole script; which part of it failed comes after.
            why = [l for l in said.splitlines() if l.startswith(("FAILED ", "DESKTOP"))]
            return good, " / ".join(why[:3]) or said[-300:]

        kinds = {p[4] for p in plants}
        if "tests" in kinds and not shutil.which("blood"):
            left = [p[0] for p in plants if p[4] == "tests"]
            plants = [p for p in plants if p[4] != "tests"]
            kinds.discard("tests")
        if "tests" in kinds:
            run(["blood", "pkg", "fetch"], 300, copy / "blood")
        for kind in sorted(kinds):
            good, why = passes(kind)
            if not good:
                print(f"already failing without a bug: {kind}: {why}")
                return 2
        for name, path, old, new, kind in plants:
            file = copy / path
            before = file.read_text()
            if before.count(old) < 1:
                print(f"NO PLACE  {name}", flush=True)
                missed.append(name)
                continue
            file.write_text(before.replace(old, new, 1))
            good, why = passes(kind)
            file.write_text(before)
            print(f"MISSED    {name}" if good else f"caught    {name}: {why.strip()[:200]}", flush=True)
            if good:
                missed.append(name)
    for name in left:
        print(f"left out, no blood on PATH: {name}")
    print(f"{len(plants) - len(missed)} of {len(plants)} caught")
    return 1 if missed or left else 0


if __name__ == "__main__":
    sys.exit(main())
