#!/usr/bin/env python3
"""names.py: whether every script of bench/ and every page of docs/ in capitals that is named somewhere is there, whether a page
that is named by its way from a file (`../X.md`), or linked in a page, lies there, and whether nothing names the folder blood/, where all of it was until December 2026.
Looks through src/, bench/, those pages, nix/, scripts/, the CI files and the skills of agents. CI runs it: a script that moves leaves no old name behind. names-test.sh tests it."""
import glob, os, re, subprocess, sys

top = os.path.realpath(os.path.dirname(os.path.abspath(__file__)) + "/..")
files = subprocess.run(["git", "-C", top, "ls-files", "--cached", "--others", "--exclude-standard", "src", "bench", "docs/[A-Z]*.md", "nix", "scripts", ".github/workflows", ".claude/skills"], capture_output=True, text=True, check=True).stdout.split()
SCRIPT = re.compile(r"(?<![\w/-])(?:\.\.?/)*(bench/[\w./-]*\w\*?)")
PAGE = re.compile(r"(?<![\w/.-])(?:docs/)?([A-Z][A-Z-]+\.md)\b")
# Elsewhere such a page is one whose folder is said.
FROM_AFAR = re.compile(r"(?<![\w/-])(docs/[A-Z][A-Z-]+\.md)\b")
# Its way from the file that names it.
WAY = re.compile(r"(?<![\w/.-])((?:\.\.?/)+(?:[\w.-]+/)*[\w-]+\.md)\b")
LINK = re.compile(r"\]\((?![a-z]+:|[/#])([^)\s#]+)")
# Pages of the repository, a skill or another project.
OTHERS = {"README.md", "CLAUDE.md", "LOOKS.md", "SKILL.md", "HANDOFF.md", "OUTLINE.md"}
# The old folder: at the start of a path, or anywhere before what was in it. Blood's own downloads and its cache are other folders of that name.
WAS = "|".join(["bench", "order", "licenses", *(os.path.basename(os.path.dirname(p)) for p in glob.glob(top + "/src/*/package.blood"))])
OLD = re.compile(rf"(?<![\w/.~-])(?:\.\.?/)*blood/[\w./*-]*|/blood/(?:(?:{WAS})/|workspace\.blood|package\.lock|(?:link|label)\.sh|[A-Z][A-Z-]+\.md)")
# What reads commits from before the move, or tells of them, and in which words.
OF_THEN = {
    ".github/workflows/blood-speed.yml": ("it was in blood/.", '"$1:blood/scoot"'),
    "bench/ctl/cost.sh": ('cd "$rust_dir/blood/bench/ctl/rust-probe"',),
    "bench/verdict.sh": ("rust/, again/ and blood/.",),
    "bench/speed/build-times.py": ("the workspace was blood/,",),
    "docs/README.md": ("`git show e83e2c775:blood/PORT.md`",),
    "docs/RUST-BUGS.md": ("in e1c2ab9c6, as `blood/*.md`",),
    "scripts/blood-trim": ("it was the folder blood/ in it",),
    "scripts/check-repo-rules": ("- No file is in blood/,", 'startswith("blood/")', "blood/ is gone", "blood/bench/ is bench/,", "blood/*.md is docs/,"),
    "scripts/release-pr": ("the workspace were in blood/,", 'startswith("blood/")', 'removeprefix("blood/")'),
}
# These make up trees of both kinds; and what was measured then stays as it was said.
OF_BOTH = ("scripts/test_blood_trim.sh", "scripts/test_check_repo_rules.py", "scripts/test_release_pr.py", "bench/speed/marks/")
lost = 0
def tell(f, n, what):
    global lost
    print(f"{f}:{n}: {what}"); lost = 1
for f in files:
    path = top + "/" + f
    # Blood's own licenses name Blood's own files, and the test of this one names what is not there.
    if f in ("bench/names.py", "bench/names-test.sh") or f.startswith("src/licenses/") or not os.path.isfile(path): continue
    try: text = open(path).read()
    except UnicodeDecodeError: continue
    ours = f.startswith(("src/", "bench/", "docs/"))
    for n, line in enumerate(text.split("\n"), 1):
        named = [(m[1], m[1]) for m in SCRIPT.finditer(line)]
        if ours: named += [("docs/" + m[1], m[1]) for m in PAGE.finditer(line) if m[1] not in OTHERS]
        else: named += [(m[1], m[1]) for m in FROM_AFAR.finditer(line)]
        # A folder that a build makes is not in git.
        named = [n for n in named if "/.blood/" not in n[0]]
        if ours:
            ways = {m[1] for m in WAY.finditer(line)} | ({m[1] for m in LINK.finditer(line)} if f.endswith(".md") else set())
            named += [(os.path.normpath(os.path.dirname(f) + "/" + w), w) for w in sorted(ways)]
        for where, name in named:
            if not glob.glob(top + "/" + where) and "git show" not in line: tell(f, n, f"there is no {name}")
        if "blood/" in line and not f.startswith(OF_BOTH):
            for words in OF_THEN.get(f, ()): line = line.replace(words, "")
            for m in OLD.finditer(line): tell(f, n, f"{m[0]} is a name from before the move: src/, bench/ or docs/ has it now")
sys.exit(lost)
