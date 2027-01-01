#!/usr/bin/env python3
"""cache-edits.py [--steps N] [--seed N] [--kinds TEXT]: whether Blood ever takes old code for
new. A small workspace of two packages has one place for each kind of edit that leaves
all lengths, names and types as they were: arguments, operands, fields, arms, constants,
bodies that change places, in the package itself and in one that it uses. A walk makes
these edits and takes them back, in any order, always in the same store, and after each
the program must print, and the tests must say, what they do from an empty store.
Blood 0.0.22 gives 9 old answers in 30 steps, at calls, names and used_arguments; 0.0.23
none in 150, 0.0.24, 0.0.28 and 0.0.30 none in 160. Stops with 1 if an answer was old, with 2 if it could not ask."""
import argparse, os, random, re, shutil, subprocess, sys, tempfile
a = argparse.ArgumentParser(); a.add_argument("--steps", type=int, default=24); a.add_argument("--seed", type=int, default=1); a.add_argument("--kinds", default=""); a = a.parse_args()

# name: (a file, its text with «X|Y» where the edit is, what is asked). The text
# before the bar is there first; the edit puts in the one after it.
LIB, OWN = "used/lib.blood", "swap/own.blood"
KINDS = {
    "arguments": (OWN, "fn g1(a: u32, b: u32) -> u32 { if a > b { a - b - b } else { a + b + b } }\npub fn k_arguments() -> u32 { g1(«TEN, THREE|THREE, TEN») }", "k_arguments()"),
    "locals": (OWN, "pub fn k_locals(a: u32, b: u32) -> u32 { let (x, y) = (a * 3, b * 5)\n    g1(«x, y|y, x») }", "k_locals(TEN, THREE)"),
    "operands": (OWN, "pub fn k_operands() -> i64 { «LEFT - RIGHT|RIGHT - LEFT» }", "k_operands()"),
    "comparison": (OWN, "pub fn k_comparison(a: u32) -> bool { a «<|>» THREE }", "k_comparison(TEN)"),
    "fields": (OWN, "struct P { x: u32, y: u32 }\nfn P.show(p: P) -> u32 { p.x * 100 + p.y }\npub fn k_fields() -> u32 { P { «x: TEN, y: THREE|y: TEN, x: THREE» }.show() }", "k_fields()"),
    "field_order": (OWN, "@derive(Copy)\nstruct Q { «x: u32, y: u32|y: u32, x: u32» }\npub fn k_field_order() -> u32 { let q = Q { x: 7, y: 9 }\n    q.x * 100 + q.y }", "k_field_order()"),
    "defaults": (OWN, "struct D { x: u32 = «TEN|THREE», y: u32 = 1 }\npub fn k_defaults() -> u32 { let d = D {}\n    d.x + d.y }", "k_defaults()"),
    "arms": (OWN, "enum E { One, Two, Three }\nfn arm(e: E) -> u32 { match e { «.One => 1, .Two => 2|.One => 2, .Two => 1», .Three => 3 } }\npub fn k_arms() -> u32 { arm(.One) * 100 + arm(.Two) * 10 + arm(.Three) }", "k_arms()"),
    "variants": (OWN, "@derive(Eq)\nenum V { «Up, Down|Down, Up» }\npub fn k_variants(v: u32) -> u32 { let w = if v > 3 { V.Up } else { V.Down }\n    if w == .Up { 1 } else { 2 } }", "k_variants(TEN)"),
    "constant": (OWN, "const N: u32 = «41|14»\npub fn k_constant() -> u32 { N * 2 }", "k_constant()"),
    "words": (OWN, 'pub fn k_words() -> str { "«ab|ba»-${«"left"|"tfel"»}" }', "k_words()"),
    "rows": (OWN, "const ROWS: [u32; 3] = [«1, 2|2, 1», 3]\npub fn k_rows(i: u32) -> u32 { ROWS[i] * 10 + ROWS[i + 1] }", "k_rows(0)"),
    "calls": (OWN, "pub fn k_calls() -> u32 { let all: Vec<u32> = []\n    «all.push(TEN)\n    all.push(THREE)|all.push(THREE)\n    all.push(TEN)»\n    all[0] * 100 + all[1] }", "k_calls()"),
    "bodies": (OWN, "fn first(x: u32) -> u32 { x «+|*» 3 }\nfn second(x: u32) -> u32 { x «*|+» 3 }\npub fn k_bodies() -> u32 { first(TEN) * 1000 + second(TEN) }", "k_bodies()"),
    "names": (OWN, "fn third(x: u32) -> u32 { x + 5 }\nfn forth(x: u32) -> u32 { x + 6 }\npub fn k_names() -> u32 { «third(1) * 10 + forth|forth(1) * 10 + third»(1) }", "k_names()"),
    "types": (OWN, "pub fn k_types(x: u32) -> u32 { (x * 30).to_«u8|u16»().to_u32() }", "k_types(TEN)"),
    "closure": (OWN, "fn both(f: (u32, u32) -> u32) -> u32 { f(TEN, THREE) }\npub fn k_closure() -> u32 { both({ x, y => «x - y|y + x» }) }", "k_closure()"),
    "loop": (OWN, "pub fn k_loop() -> u64 { let s: u64 = 0\n    for i in «2..5u64|1..5u64» { s = s * 10 + i }\n    s }", "k_loop()"),
    "ifs": (OWN, "pub fn k_ifs(x: u32) -> u32 { if x > 5 { «TEN } else { THREE|THREE } else { TEN» } }", "k_ifs(TEN)"),
    "used_arguments": (LIB, "fn h(a: u32, b: u32) -> u32 { if a > b { a - b - b } else { a + b + b } }\npub fn used_arguments() -> u32 { h(«A, B|B, A») }", "used.used_arguments()"),
    "used_constant": (LIB, "pub const SIZE: u32 = «17|71»", "used.SIZE"),
    "used_inline": (LIB, "pub fn small(x: u32) -> u32 { x * «2 + 3|3 + 2» }", "used.small(TEN)"),
    "used_generic": (LIB, "pub fn pick<T: std.Copy>(a: T, b: T) -> T { let (x, y) = (a, b)\n    «x|y» }", "used.pick(TEN, THREE)"),
    "used_parameters": (LIB, "pub fn less(«a: u32, b: u32|b: u32, a: u32») -> u32 { a * 2 + b }", "used.less(TEN, THREE)"),
}
KINDS = {k: v for k, v in KINDS.items() if a.kinds in k}
HEAD = {OWN: "namespace swap\n\nconst TEN: u32 = 10\nconst THREE: u32 = 3\nconst LEFT: i64 = 100\nconst RIGHT: i64 = 1\n", LIB: "namespace used\n\nconst A: u32 = 10\nconst B: u32 = 3\n"}
if "arguments" not in KINDS: HEAD[OWN] += "fn g1(a: u32, b: u32) -> u32 { if a > b { a - b - b } else { a + b + b } }\n"
top = tempfile.mkdtemp(prefix="blood-edits-")

def write(root, edited, wants=None):
    texts = dict(HEAD)
    for k, (where, text, _) in KINDS.items():
        texts[where] += "\n" + re.sub("«(.*?)\\|(.*?)»", lambda m: m[2 if k in edited else 1], text, flags=re.S) + "\n"
    texts["swap/main.blood"] = "namespace swap\n\npub fn main() -> u8 needs { std.sys.Host } {\n" + "".join('    std.sys.Stdio.eprintln("%s=${%s}")\n' % (k, v[2]) for k, v in KINDS.items()) + "    0\n}\n"
    texts["workspace.blood"] = 'Workspace { members: ["used", "swap"] }\n'
    texts["used/package.blood"] = 'Package {\n    name: "used"\n}\n'
    texts["swap/package.blood"] = 'Package {\n    name: "swap"\n    entry: "swap.main"\n    deps: [Dep { name: "used", source: .Path { path: "../used" } }]\n}\n'
    if wants: texts["swap/own_tests.blood"] = "namespace swap\n\n" + "\n".join('test "%s" { assert "${%s}" == "%s" }\n' % (k, KINDS[k][2], w) for k, w in wants.items())
    for f, t in texts.items():
        f = root + "/" + f; os.makedirs(os.path.dirname(f), exist_ok=True)
        # As an editor does: only what changed is written.
        if not os.path.exists(f) or open(f).read() != t: open(f, "w").write(t)

def stop(why): print(why, file=sys.stderr); raise SystemExit(2)
def blood(root, home, *args):
    os.makedirs(home, exist_ok=True)
    env = dict(os.environ, HOME=home, BLOOD_DB=home + "/db", BLOOD_CACHE_DIR=home + "/cache", TMPDIR="/tmp")
    r = subprocess.run(["blood", *args], cwd=root, env=env, capture_output=True, text=True, timeout=180); return r.returncode, r.stdout + r.stderr
def says(root, home, mode):
    code, out = blood(root, home, "build", mode, "-o", home + "/out", "swap")
    if code: stop("it does not build:\n" + out[-4000:])
    r = subprocess.run([home + "/out"], capture_output=True, text=True); return dict(l.split("=", 1) for l in (r.stdout + r.stderr).splitlines() if "=" in l)
def failing(root, home):
    code, out = blood(root, home, "test", "swap", "--engine", "native")
    if "picked=%d" % len(KINDS) not in out: stop("the tests did not run:\n" + out[-3000:])
    return {k for k in KINDS if re.search(r"^swap\.%s \(.*\n +fail" % k, out, re.M)}

try:
    want = []
    for name, edited in (("before", ()), ("after", tuple(KINDS))):
        root = top + "/" + name; write(root, edited); want.append(says(root, top + "/home-" + name, "--release")); shutil.rmtree(top + "/home-" + name)
    same = [k for k in KINDS if want[0][k] == want[1][k]]
    if set(same) - {"field_order", "used_inline", "variants"}: stop("these edits change nothing: %s" % same)
    dice, root, home, edited, old = random.Random(a.seed), top + "/walk", top + "/home", set(), {}
    order = list(KINDS); dice.shuffle(order)
    for step in range(a.steps + 1):
        if step:
            # Each once by itself, then some at a time.
            for k in [order[step - 1]] if step <= len(order) else dice.sample(order, min(len(order), dice.randrange(1, 4))): edited ^= {k}
        write(root, edited, want[0]); right = {k: want[k in edited][k] for k in KINDS}
        for mode in ("--release", "--dev"):
            got = says(root, home, mode)
            for k in KINDS:
                if got.get(k) != right[k]: old.setdefault((mode, k), "%s, should be %s (step %d)" % (got.get(k), right[k], step))
        got, should = failing(root, home), {k for k in edited if k not in same}
        for k in got ^ should: old.setdefault(("test", k), "%s (step %d)" % ("kept a pass" if k in should else "kept a failure", step))
    for (mode, k), what in sorted(old.items()): print("OLD %s %s: %s" % (mode, k, what))
    print("%d kinds of edits, %d steps, seed %d: %d answers were old" % (len(KINDS), a.steps, a.seed, len(old))); sys.exit(1 if old else 0)
finally: shutil.rmtree(top, True)
