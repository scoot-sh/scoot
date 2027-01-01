#!/usr/bin/env python3
"""package-plants.py: puts one bug at a time into a copy of what packages and
checks the programs in Blood, and asks the named test to notice it.

usage: package-plants.py [NAME..]     needs Python 3.11, git and nix; any folder
       package-plants.py --check      only sees that each bug still has its place
"""
import os
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

import planting

ROOT = Path(__file__).resolve().parents[2]
CI = ".github/workflows/ci.yml"
FILTERS = [sys.executable, "scripts/check-ci-filters.py"]
FILTER_TESTS = [sys.executable, "scripts/test_check_ci_filters.py"]
LABEL = ["bench/package/version.sh"]
ORDER = ["bash", "bench/package/order-test.sh"]
UPDATE = [sys.executable, "scripts/test_update_blood.py"]
SWITCH = ["nix", "eval", "--raw", ".#checks.aarch64-linux.blood-switch.drvPath"]
RULES = [sys.executable, "scripts/check-repo-rules"]

PLANTS = [
    # The CI job and what starts it.
    ("a blood change runs nothing", CI, "bloodtest.rules)\n                  blood=true ;;",
     "bloodtest.rules) ;;", FILTERS),
    ("the compiler's pin does not run blood", CI, "nix/blood-release.json | nix/blood-apps.nix)", "nix/blood-apps.nix)", FILTER_TESTS),
    ("blood's documents run the job", CI, "                *.md | docs/* | dev/*) ;;\n", "", FILTER_TESTS),
    ("a blood change runs the lab's jobs too", CI, "bloodtest.rules)\n                  blood=true",
     "bloodtest.rules)\n                  docs_site=true\n                  blood=true", FILTER_TESTS),
    ("ci-ok does not wait for blood", CI, "      - lab-gl\n      - blood\n", "      - lab-gl\n", RULES),
    ("the job always runs", CI, "    if: ${{ !cancelled() && needs.changes.outputs.blood != 'false' }}\n    strategy:\n", "    strategy:\n", RULES),
    ("an unknown path leaves blood out", CI, "                  nix_flake=true\n                  blood=true\n                  blood_tools=true\n                  blood_ship=true\n                  blood_distro=true ;;\n              esac",
     "                  nix_flake=true\n                  blood_tools=true\n                  blood_ship=true\n                  blood_distro=true ;;\n              esac", FILTER_TESTS),
    ("the gate is not handed on", CI, '            echo "blood=$blood"\n', "", FILTER_TESTS),
    ("a recipe for Debian waits for the night", CI, "packaging/scootgreet/*)\n                  blood_ship=true\n                  blood_distro=true ;;",
     "packaging/scootgreet/*)\n                  blood_ship=true ;;", FILTERS),
    ("what greetd starts is packed and not tried", CI, "packaging/scootgreet/*)\n                  blood_ship=true\n                  blood_distro=true ;;",
     "packaging/scootgreet/*) ;;", FILTERS),
    ("a protocol nobody credits", "NOTICE", "src/scoot-protocols/xml/ holds", "src/scoot-protocols/ holds", RULES),
    # What a build is called.
    ("a pre-release tag counts", "src/label.sh", " --exclude 'v*-*'", "", LABEL),
    ("the outer repository names an unpacked copy", "src/label.sh", '[ ! "$top" -ef "$root" ]', "false", LABEL),
    ("a tag of another version is taken for this one", "src/label.sh", ' && [ "${BASH_REMATCH[1]}" = "$version" ]', "", LABEL),
    ("the count is off by one", "src/label.sh", "+${BASH_REMATCH[2]}.g", "+$((BASH_REMATCH[2] + 1)).g", LABEL),
    ("version.blood stays changed", "src/label.sh", "trap 'cp \"$kept\" \"$file\"; rm", "trap 'rm", LABEL),
    ("a failed build passes", "src/label.sh", '\n"$@"\n', '\n"$@" || true\n', LABEL),
    # How old the lists of the order of functions are.
    ("the code is cut otherwise than the lists were traced", "src/link.sh", '-### ") exit 1 ;;', '-### ") : ;;', ORDER),
    ("only a program with a list has its code cut as the lists were traced", "src/link.sh",
     '-### ") exit 1 ;;', '-### ") [ -z "${BLOOD_ORDER:-}" ] || exit 1 ;;', ORDER),
    ("the question what the C compiler is writes over the count", "src/link.sh",
     'if [ -n "$said" ] && [ ${#files[@]} != 0 ]; then', 'if [ -n "$said" ]; then', ORDER),
    ("a list that nobody held against the program is as good as any", "src/link.sh",
     '[ -s "$file" ] || { bad+=(', '[ -s "$file" ] || { : $(', ORDER),
    ("a list however old is good enough for who has to refuse it", "src/link.sh", "[ $word = warning: ] || exit 1", ":", ORDER),
    ("who builds the package with a patch loses it to an old list", "src/link.sh", "[ $word = warning: ] || exit 1", "exit 1", ORDER),
    ("the merge queue does not fail on an old list", "bench/package/package.sh", 'FAILED) wrong "$line" ;;', 'FAILED) echo "$line" ;;', ORDER),
    ("the night only warns of an old list", "bench/package/package.sh", 'if [ -n "$again" ]; then wrong "$line";', 'if false; then wrong "$line";', ORDER),
    ("a release is built with a list however old", "nix/blood-distro.nix", 'compile "--held"', 'compile "--told"', ORDER),
    ("nobody is warned half way", "src/link.sh", "$((much * 200))", "$((much * 100))", ORDER),
    # What is left of the switch, and the modules.
    ("off by default", "nix/modules/blood.nix", "default = true;", "default = false;", SWITCH),
    ("off is taken without a word", "nix/modules/blood.nix", "assertion = config.programs.scoot.blood.enable;", "assertion = true;", SWITCH),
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
    ("what blood-nix mended after a release is left out", "scripts/update-blood", '[ "$wanted" != "$version" ]; then', "true; then", UPDATE),
    ("a system without an archive is let through", "scripts/update-blood", "{43}=\"' ||", "{43}=\"' || true ||", UPDATE),
    ("a tag that has another Blood is taken", "scripts/update-blood", '[ "$version" = "$wanted" ] ||', "true ||", UPDATE),
    ("any word is a version", "scripts/update-blood", """"$wanted" | grep -Eqx '[0-9]+(\\.[0-9]+)+'""", '"$wanted" | grep -q .', UPDATE),
    ("the pin's line has moved", "flake.nix", '    url = "github:steveyackey/blood-nix/', '     url = "github:steveyackey/blood-nix/', UPDATE),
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
