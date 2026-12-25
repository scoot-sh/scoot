#!/usr/bin/env python3
"""keys-plants.py [NAME...]: plants bugs in how text is typed, which layout counts,
scrolls of the fingers, terminals and clicked panels, one at a time in a copy, and
runs the tests beside it. Every one must make a test fail. PLANTS_DIR keeps the copy
for the next run. Run with blood on PATH."""
import os, shutil, subprocess, sys, tempfile
here = os.path.dirname(os.path.dirname(os.path.realpath(__file__)))
if shutil.which("blood") is None: sys.exit("no blood on PATH")
K = "scoot/"
BUGS = [
    ("type-first-key", "sheet", "s.strokes.contains(found[0])", "false", "sheet_tests"),
    ("type-two-at-once", "sheet", "if n > 1 || found[0] == 0", "if found[0] == 0", "sheet_tests"),
    ("type-first-layout", "sheet", "0, 0, 0, 0, 0, layout)", "0, 0, 0, 0, 0, 0)", "sheet_tests"),
    ("type-other-numbers", "sheet", "if usual != 0 && !s.strokes", "if usual == 0 && !s.strokes", "sheet_tests"),
    ("type-locks", "sheet", "Xkb.mods(state, 8) != 0 || ", "", "sheet_tests"),
    ("chord-dearest", "chord", "m.popcount() < (best ?? 0).popcount()", "m.popcount() > (best ?? 0).popcount()", "chord_tests"),
    ("chord-far-bits", "chord", "if mask >> REAL.to_u32() != 0 { return false }", "", "chord_tests"),
    ("dead-last-wins", "compose", "c != 0 && !pairs.contains(c)", "c != 0", "sheet_tests"),
    ("dead-any-first", "compose", "strokes.contains(x) && is_dead(x)", "is_dead(x) && deads.is_empty()", "sheet_tests"),
    ("dead-half", "obey", "ours = s.play(more) || ours", "ours = more.n > 9 || ours", "layouts_tests"),
    ("key-ctrl-left", "keys", "holders.key(bit_of(m)) else", "Option.Some([42u32, 0, 29, 56, 0, 0, 125][bit_of(m)]) else", "sheet_tests"),
    ("key-first-layout", "keys", "k.sheets[k.layout].plain.find_index", "k.sheets[0].plain.find_index", "sheet_tests"),
    ("name-first-layout", "keys", "k.sheets[k.layout].name.clone()", "k.sheets[0].name.clone()", "sheet_tests"),
    ("changed-each-key", "remote", "told[3] != was && s.desk", "s.desk", "layouts_tests"),
    ("changed-never", "remote", "told[3] != was && s.desk", "told[3] > was + 9 && s.desk", "layouts_tests"),
    ("bind-no-latin", "remote", "s.keyboard.latin(key) ?? symbol", "symbol", "layouts_tests"),
    ("bind-latin-first", "remote", " || s.binds.find(mods, .Key { symbol }) is .Some(_) { return symbol }", " { return symbol }", "layouts_tests"),
    ("click-by-keys", "obey", "if by is .Socket { s.world.spend_click(a) }", "s.world.spend_click(a)", "hands_tests"),
    ("click-commit", "hands", "s.act(.FocusWindowId { id }, by)?", "s.act(.FocusWindowId { id }, .Socket)?", "hands_tests"),
    ("click-nobody", "act", " || action is .FocusWindowId { id } && w.window_at(id.n) is .None", "", "hands_tests"),
    ("scroll-midway", "claim", "c.of[axis] is .Nobodys && bound", "bound", "claim_tests"),
    ("scroll-let-go", "claim", "c.of[axis] is .Ours { .. } || c.of", "bound && c.of[axis] is .Ours { .. } || c.of", "claim_tests"),
    ("scroll-stop-told", "claim", "let ours = c.of[axis] is .Ours { .. }", "let ours = c.of[axis] is .Ours { .. } && !lifted", "claim_tests"),
    ("scroll-no-claim", "hands", "let ours = if fingers {", "let ours = if fingers && false {", "hands_tests"),
    ("scroll-wheel-too", "hands", "let ours = if fingers {", "let ours = if fingers || true {", "hands_tests"),
    ("vt-not-listed", "bind", "if on_screen { for i in", "if !on_screen { for i in", "bind_tests"),
    ("vt-taken", "bind", "} else if on_screen && terminal(", "} else if !on_screen && terminal(", "bind_tests"),
    ("vt-eleven", "bind", "symbol < F1 + 12", "symbol < F1 + 11", "bind_tests"),
]
top = os.environ.get("PLANTS_DIR") or tempfile.mkdtemp(prefix="blood-keys-plants-"); missed = []
try:
    os.makedirs(top, exist_ok=True)
    subprocess.run(["rsync", "-a", "--delete", "--exclude", ".blood", here + "/", top + "/ws/"], check=True)
    env = dict(os.environ, BLOOD_DB=top + "/ws/.blood")
    def tests(names):
        r = subprocess.run(["timeout", "180", "blood", "test", *names, "--timeout", "60"], cwd=top + "/ws/scoot", env=env, capture_output=True, text=True)
        return r.returncode, r.stdout + r.stderr
    code, said = tests(sorted({b[4] + ".blood" for b in BUGS}))
    if code: sys.exit("the tests fail without a bug:\n" + said[-3000:])
    for name, path, old, new, by in BUGS:
        if sys.argv[1:] and name not in sys.argv[1:]: continue
        file = top + "/ws/" + K + path + ".blood"; good = open(file).read()
        if good.count(old) != 1: sys.exit("%s: its place is there %d times" % (name, good.count(old)))
        open(file, "w").write(good.replace(old, new)); code, said = tests([by + ".blood"]); open(file, "w").write(good)
        # One that does not compile proves nothing.
        how = "DOES NOT BUILD" if "rejected" in said else "ran out of time" if code == 124 else "caught" if code else "MISSED"
        if how != "caught": missed.append(name)
        print("%-20s %s" % (name, how), flush=True)
        if how == "DOES NOT BUILD": print(said[-700:])
finally:
    if not os.environ.get("PLANTS_DIR"): shutil.rmtree(top, ignore_errors=True)
print("all caught" if not missed else "NOT CAUGHT: " + " ".join(missed)); sys.exit(bool(missed))
