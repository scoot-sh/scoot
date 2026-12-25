#!/usr/bin/env python3
"""names.py: whether every script of bench/ and every page of blood/ that is named somewhere is there.
Looks through blood/, nix/, scripts/ and the CI file. CI runs it: a script that moves leaves no old name behind."""
import glob, os, re, subprocess, sys

top = os.path.realpath(os.path.dirname(os.path.abspath(__file__)) + "/../..")
files = subprocess.run(["git", "-C", top, "ls-files", "--cached", "--others", "--exclude-standard", "blood", "nix", "scripts", ".github/workflows/ci.yml"], capture_output=True, text=True, check=True).stdout.split()
SCRIPT = re.compile(r"(?<![\w/-])(?:\.\.?/)?(?:blood/)?(bench/[\w./-]*\w\*?)")
PAGE = re.compile(r"(?<![\w/.-])(?:\.\./|blood/)?([A-Z][A-Z-]+\.md)\b")
# Pages of the repository, a skill or another project.
OTHERS = {"README.md", "CLAUDE.md", "LOOKS.md", "SKILL.md", "HANDOFF.md", "OUTLINE.md"}
lost = 0
for f in files:
    path = top + "/" + f
    if f == "blood/bench/names.py" or not os.path.isfile(path): continue
    try: text = open(path).read()
    except UnicodeDecodeError: continue
    for n, line in enumerate(text.split("\n"), 1):
        named = [("blood/" + m[1], m[1]) for m in SCRIPT.finditer(line)]
        if f.startswith("blood/"): named += [("blood/" + m[1], m[1]) for m in PAGE.finditer(line) if m[1] not in OTHERS]  # A folder that a build makes is not in git.
        named = [n for n in named if "/.blood/" not in n[0]]
        for where, name in named:
            if not glob.glob(top + "/" + where) and "git show" not in line:
                print(f"{f}:{n}: there is no {name}"); lost = 1
sys.exit(lost)
