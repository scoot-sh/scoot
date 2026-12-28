#!/usr/bin/env python3
"""package-plants.py: puts one bug at a time into a copy of what packages and
checks the programs in Blood, and asks the named test to notice it.

usage: package-plants.py [NAME..]     needs Python 3.11, git, cargo and nix; any folder
       package-plants.py --check      only sees that each bug still has its place
"""
import os
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

import planting

ROOT = Path(__file__).resolve().parents[3]
CI = ".github/workflows/ci.yml"
FILTERS = [sys.executable, "scripts/check-ci-filters.py"]
FILTER_TESTS = [sys.executable, "scripts/test_check_ci_filters.py"]
LABEL = ["blood/bench/package/version.sh"]
ORDER = ["bash", "blood/bench/package/order-test.sh"]
UPDATE = [sys.executable, "scripts/test_update_blood.py"]
SWITCH = ["nix", "eval", "--raw", ".#checks.aarch64-linux.blood-switch.drvPath"]
RULES = [sys.executable, "scripts/check-repo-rules"]

PLANTS = [
    # The CI job and what starts it.
    ("a blood change runs nothing", CI, "bloodtest.rules)\n                  blood=true ;;",
     "bloodtest.rules) ;;", FILTERS),
    ("the compiler's pin does not run blood", CI, "nix/blood.nix | nix/blood-apps.nix |", "nix/blood-apps.nix |", FILTER_TESTS),
    ("blood's documents run the job", CI, "                *.md | docs/* | dev/*) ;;\n", "", FILTER_TESTS),
    ("a blood change runs the compositor's jobs too", CI, "bloodtest.rules)\n                  blood=true",
     "bloodtest.rules)\n                  scoot=true\n                  blood=true", FILTER_TESTS),
    ("ci-ok does not wait for blood", CI, "      - portal\n      - blood\n", "      - portal\n", RULES),
    ("the job always runs", CI, "    if: ${{ !cancelled() && needs.changes.outputs.blood != 'false' }}\n    strategy:\n", "    strategy:\n", RULES),
    ("an unknown path leaves blood out", CI, "                  promo=true\n                  blood=true\n",
     "                  promo=true\n", FILTER_TESTS),
    ("the gate is not handed on", CI, '            echo "blood=$blood"\n', "", FILTER_TESTS),
    ("a push to main always runs blood", CI, 'elif [ "$EVENT" = push ] &&', "elif false &&", FILTER_TESTS),
    ("a push to main leaves Rust's jobs out", CI, 'if [ "$EVENT" != push ]; then\n            scoot=false',
     "if true; then\n            scoot=false", FILTER_TESTS),
    ("what greetd starts is packed and not tried", CI, "packaging/scootgreet/*)\n                  blood_ship=true ;;",
     "packaging/scootgreet/*) ;;", FILTERS),
    ("a protocol nobody credits", "NOTICE", "blood/scoot-protocols/xml/ holds", "blood/scoot-protocols/ holds", RULES),
    # What a build is called.
    ("a pre-release tag counts", "blood/label.sh", " --exclude 'v*-*'", "", LABEL),
    ("the outer repository names an unpacked copy", "blood/label.sh", '[ ! "$top" -ef "$root" ]', "false", LABEL),
    ("a tag of another version is taken for this one", "blood/label.sh", ' && [ "${BASH_REMATCH[1]}" = "$version" ]', "", LABEL),
    ("the count is off by one", "blood/label.sh", "+${BASH_REMATCH[2]}.g", "+$((BASH_REMATCH[2] + 1)).g", LABEL),
    ("version.blood stays changed", "blood/label.sh", "trap 'cp \"$kept\" \"$file\"; rm", "trap 'rm", LABEL),
    ("a failed build passes", "blood/label.sh", '\n"$@"\n', '\n"$@" || true\n', LABEL),
    # How old the lists of the order of functions are.
    ("a program without a list has those behind it cut otherwise than their lists were traced", "blood/link.sh",
     '|| set -- "$@" -Wl,--as-needed ;;', "|| : ;;", ORDER),
    ("the question what the C compiler is writes over the count", "blood/link.sh",
     'if [ -n "$said" ] && [ ${#files[@]} != 0 ]; then', 'if [ -n "$said" ]; then', ORDER),
    ("a list that nobody held against the program is as good as any", "blood/link.sh",
     '[ -s "$file" ] || { bad+=(', '[ -s "$file" ] || { : $(', ORDER),
    ("a list however old is good enough for who has to refuse it", "blood/link.sh", "[ $word = warning: ] || exit 1", ":", ORDER),
    ("who builds the package with a patch loses it to an old list", "blood/link.sh", "[ $word = warning: ] || exit 1", "exit 1", ORDER),
    ("the merge queue does not fail on an old list", "blood/bench/package/package.sh", 'FAILED) wrong "$line" ;;', 'FAILED) echo "$line" ;;', ORDER),
    ("a release is built with a list however old", "nix/blood-distro.nix", 'compile "--held"', 'compile "--told"', ORDER),
    ("nobody is warned half way", "blood/link.sh", "$((much * 200))", "$((much * 100))", ORDER),
    # The switch in the modules.
    ("off by default", "nix/modules/blood.nix", "default = true;", "default = false;", SWITCH),
    ("the switch does nothing", "flake.nix", "if config.programs.scoot.blood.enable or true then", "if true then", SWITCH),
    ("scoot itself stays Blood's with the switch off", "flake.nix",
     " // nixpkgs.lib.optionalAttrs (built ? scoot-rust) { default = built.scoot-rust; }", "", SWITCH),
    ("nix run starts Rust's scoot", "flake.nix", "default = blood.scoot;", "default = scoot;", SWITCH),
    ("off, and nobody is told", "nix/modules/blood.nix", "lib.optional (!config.programs.scoot.blood.enable)", "lib.optional false", SWITCH),
    ("a name of one of Rust's gives Rust", "flake.nix", "          scootbar-rust = scootbar;", "          scootbar-rust = scootbar;\n          inherit scootbar;", SWITCH),
    ("a Mac cannot render looks", "nix/blood-apps.nix", '      optOnMac = "s";\n      description = "The look', '      description = "The look', SWITCH),
    ("home-manager overrules a package set by hand", "flake.nix",
     "mkDefault (built.default or null);\n              # The look catalog's render binary",
     "mkForce (built.default or null);\n              # The look catalog's render binary", SWITCH),
    ("NixOS overrules a package set by hand", "flake.nix",
     "mkDefault (built.default or null);\n              # The login screen behind",
     "mkForce (built.default or null);\n              # The login screen behind", SWITCH),
    ("a package under a name no Rust one has", "nix/blood-apps.nix", 'binary = "scoot-look";', 'binary = "scootlook";', SWITCH),
    ("the greeter is left out", "nix/blood-apps.nix", "    scootgreet = {", "    scootgreeter = {", SWITCH),
    # Moving to another release of the compiler.
    ("the hash goes to the wrong system", "scripts/update-blood", "{n;s/sha256", "{s/sha256", UPDATE),
    ("a system without an archive is let through", "scripts/update-blood", "grep -Eqx '[0-9a-f]{64}' ||", "grep -Eq '' ||", UPDATE),
    ("any word is a version", "scripts/update-blood", "grep -Eqx '[0-9]+(\\.[0-9]+)+'", "grep -q .", UPDATE),
    ("the pin's version line has moved", "nix/blood.nix", '  version = "0.', '   version = "0.', UPDATE),
]


def main():
    wanted = sys.argv[1:]
    if wanted == ["--check"]:
        return planting.check(ROOT, PLANTS)
    plants = [p for p in PLANTS if not wanted or p[0] in wanted]
    strange = set(wanted) - {p[0] for p in PLANTS}
    if strange:
        print("no such plant:", *sorted(strange))
        return 2
    missed = []
    with tempfile.TemporaryDirectory() as tmp:
        copy = Path(tmp) / "copy"
        subprocess.run(["git", "clone", "-q", "--shared", ROOT, copy], check=True)
        # What is not committed yet is meant too.
        listed = subprocess.run(["git", "-C", ROOT, "ls-files", "-mo", "--exclude-standard"], check=True,
                                capture_output=True, text=True).stdout.split("\n")
        for f in filter(None, listed):
            if (ROOT / f).is_file():
                (copy / f).parent.mkdir(parents=True, exist_ok=True)
                shutil.copy2(ROOT / f, copy / f)
        subprocess.run(["git", "-C", copy, "add", "-A"], check=True)
        env = {**os.environ, "PATH": f"{Path(sys.executable).parent}:{os.environ['PATH']}"}

        def passes(command):
            done = subprocess.run(command, cwd=copy, env=env, capture_output=True, text=True, timeout=900)
            return done.returncode == 0

        for command in {tuple(p[4]) for p in plants}:
            if not passes(command):
                print("already failing without a bug:", *command)
                return 2
        for name, path, old, new, command in plants:
            if why := planting.misfit(copy, (name, path, old, new, command)):
                print(f"NO PLACE  {name}: {why}")
                missed.append(name)
                continue
            file = copy / path
            before = file.read_text()
            file.write_text(before.replace(old, new, 1))
            seen = not passes(command)
            file.write_text(before)
            print(f"{'caught  ' if seen else 'MISSED  '}  {name}", flush=True)
            if not seen:
                missed.append(name)
    print(f"{len(plants) - len(missed)} of {len(plants)} caught")
    return 1 if missed else 0


if __name__ == "__main__":
    sys.exit(main())
