#!/usr/bin/env python3
"""names.py: whether every script of bench/ and every page of docs/ in capitals that is named somewhere is there.
Looks through src/, bench/, those pages, nix/, scripts/, the CI files and the skills of agents. CI runs it: a script that moves leaves no old name behind."""
import glob, os, re, subprocess, sys

top = os.path.realpath(os.path.dirname(os.path.abspath(__file__)) + "/..")
files = subprocess.run(["git", "-C", top, "ls-files", "--cached", "--others", "--exclude-standard", "src", "bench", "docs/[A-Z]*.md", "nix", "scripts", ".github/workflows", ".claude/skills"], capture_output=True, text=True, check=True).stdout.split()
SCRIPT = re.compile(r"(?<![\w/-])(?:\.\.?/)*(bench/[\w./-]*\w\*?)")
PAGE = re.compile(r"(?<![\w/.-])(?:(?:\.\./)*docs/|\.\./)?([A-Z][A-Z-]+\.md)\b")
# Elsewhere such a page is one whose folder is said.
FROM_AFAR = re.compile(r"(?<![\w/-])(docs/[A-Z][A-Z-]+\.md)\b")
# Pages of the repository, a skill or another project.
OTHERS = {"README.md", "CLAUDE.md", "LOOKS.md", "SKILL.md", "HANDOFF.md", "OUTLINE.md"}
lost = 0
for f in files:
    path = top + "/" + f
    # Blood's own licenses name Blood's own files.
    if f == "bench/names.py" or f.startswith("src/licenses/") or not os.path.isfile(path): continue
    try: text = open(path).read()
    except UnicodeDecodeError: continue
    for n, line in enumerate(text.split("\n"), 1):
        named = [(m[1], m[1]) for m in SCRIPT.finditer(line)]
        if f.startswith(("src/", "bench/", "docs/")): named += [("docs/" + m[1], m[1]) for m in PAGE.finditer(line) if m[1] not in OTHERS]
        else: named += [(m[1], m[1]) for m in FROM_AFAR.finditer(line)]
        # A folder that a build makes is not in git.
        named = [n for n in named if "/.blood/" not in n[0]]
        for where, name in named:
            if not glob.glob(top + "/" + where) and "git show" not in line:
                print(f"{f}:{n}: there is no {name}"); lost = 1
sys.exit(lost)
