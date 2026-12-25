#!/usr/bin/env python3
"""speed-plants.py [NAME...]: plants bugs in what was made faster (blur, frost, the
entry reader, laying rows, samples, what the launcher keeps), one at a time in a copy, and runs the tests
beside it. Every one must make a test fail. None only swaps two things: Blood 0.0.22
may take old code for such an edit (cache-order.sh). Run with blood on PATH."""
import os, re, shutil, subprocess, sys, tempfile
here = os.path.dirname(os.path.dirname(os.path.realpath(__file__)))
if shutil.which("blood") is None: sys.exit("no blood on PATH")
BLUR, FROST, RIM, ENTRY, LAY, SAMPLE, LAYER, FILES, KEPT = "scootkit/blur.blood", "scootui/draw/frost.blood", "scootui/frost.blood", "scootkit/entry.blood", "scootui/draw/lay.blood", "scootlaunch/looks/sample.blood", "scootui/draw/layer.blood", "scootlaunch/files.blood", "scootlaunch/kept.blood"
BAKE, SCREEN, KEYS, SOFT = "scootui/draw/bake.blood", "scootui/draw/screen.blood", "scootui/keyboard.blood", "scootui/draw/soft.blood"
BLEND, PAINT, FONT, COPIES = "scoot/blend.blood", "scoot/paint.blood", "scootui/draw/font.blood", "scootbg/copies.blood"
TESTS = {COPIES: "copies_tests.blood", BLEND: "blend_tests.blood", PAINT: "blend_tests.blood picture_tests.blood", FONT: "draw/lean_tests.blood", BLUR: "blur_tests.blood", FROST: "draw/frost_tests.blood frost_tests.blood", RIM: "frost_tests.blood", ENTRY: "entry_tests.blood", LAY: "draw/lay.blood", LAYER: "draw/run_tests.blood", SAMPLE: "looks/sample_tests.blood", FILES: "files_tests.blood kept_tests.blood", KEPT: "kept_tests.blood", BAKE: "draw/bake_tests.blood", SCREEN: "draw/screen_tests.blood", KEYS: "keyboard_tests.blood", SOFT: "draw/soft_tests.blood", "scootui/draw/pieces.blood": "draw/soft_tests.blood", "scootui/surface.blood": "shell_tests.blood", "scootnotify/spares.blood": "spares_tests.blood"}
BUGS = [
    ("blur-half", BLUR, "Mean { half: all / 2,", "Mean { half: all / 2 + 1,"),
    ("blur-share", BLUR, "(1u32 << 24) / all + 1", "(1u32 << 24) / all"),
    ("blur-last-rows", BLUR, "        y += 4\n", "        y += 5\n"),
    ("blur-window", BLUR, "(y - std.num.min(y, radius)) % (radius + 1)", "(y - std.num.min(y, radius + 1)) % (radius + 1)"),
    ("blur-tail", BLUR, "for c in 0..stride - i * 16 {", "for c in 0..stride - i * 16 - 1 {"),
    ("blur-two-passes", BLUR, "for _ in 0..3u64 {", "for _ in 0..2u64 {"),
    ("blur-right-edge", BLUR, "std.num.min(x + radius + 1, last)", "std.num.min(x + radius, last)"),
    ("frost-margin", FROST, "let by = 3 * p.radius(sigma)", "let by = 2 * p.radius(sigma)"),
    ("frost-good", FROST, "p.good = inner(p.part, 3 * radius, p.all())", "p.good = p.part"),
    ("frost-inner-edge", FROST, "if r.right() < all.w { r.right() - by }", "if r.right() < all.w { r.right() }"),
    ("frost-neighbor", FROST, "* ratio + 3.0", "* ratio - 1.0"),
    ("frost-start", FROST, "* ratio - 3.0, 0.0", "* ratio + 2.0, 0.0"),
    ("frost-rows-from", FROST, ".seen_from(p.part.y, p.part.h)", ".seen_from(0, p.part.h)"),
    ("frost-columns-from", FROST, ".seen_from(p.part.x, p.part.w)", ".seen_from(0, p.part.w)"),
    ("frost-all-held", FROST, "priv const STEP: i64 = 32", "priv const STEP: i64 = 512"),
    ("rim-never-grows", RIM, "if p.shows(p.under(at, wish.width, wish.height)) {", "if true {"),
    ("rim-forgets", RIM, "had.meet(p.all()).union(", "scootui.draw.geom.NONE.union("),
    ("rim-row", RIM, "scootui.draw.frost.HEAD + y * row", "scootui.draw.frost.HEAD + (y + 1) * row"),
    ("rim-keeps-lost", RIM, "else { f.entries[i].seen = Seen.Nothing; return }", "else { return }"),
    ("entry-no-bit", ENTRY, "e.there[bit / 64] = e.there[bit / 64] | 1u64 << (bit % 64).to_u32()", "e.there[bit / 64] = 1u64 << (bit % 64).to_u32()"),
    ("entry-keeps-keys", ENTRY, "    e.keys.clear()\n", ""),
    ("entry-keeps-groups", ENTRY, "    e.groups.clear()\n", ""),
    ("entry-keeps-notes", ENTRY, "    e.notes.clear()\n", ""),
    ("entry-empty-locale", ENTRY, "if at == open + 1 || at + 1 >= p.to", "if at + 1 >= p.to"),
    ("entry-plain", ENTRY, "c - '0' < 10 || c == '-'", "c - '0' < 10 || c == '-' || c == ' '"),
    ("lay-solid", LAY, "a & b & SOLID != SOLID", "a & SOLID != SOLID"),
    ("lay-solid-bits", LAY, "const SOLID: u64 = 0xff00_0000_ff00_0000", "const SOLID: u64 = 0xfe00_0000_fe00_0000"),
    ("lay-empty", LAY, "if a | b != 0 {", "if a != 0 {"),
    ("lay-nothing", LAY, "load_u64_le(l.pixels, d + i) | std.bytes.load_u64_le(l.pixels, d + i + 8) != 0", "load_u64_le(l.pixels, d + i) != 0"),
    ("run-stale", LAYER, "                last = under\n", ""),
    ("run-never-new", LAYER, "under.1 ^ last.1) != 0", "under.1 ^ last.1) > 0xff"),
    ("run-half-seen", LAYER, "under.0 ^ last.0 | under.1 ^ last.1", "under.0 ^ last.0"),
    ("run-solid-green", LAYER, "ink.color.g.to_u32() << 8)", "ink.color.b.to_u32() << 8)"),
    ("run-solid-alpha", LAYER, "0xff000000 | halves(ink.color).rb", "halves(ink.color).rb"),
    ("sample-column", SAMPLE, "(r * 3).to_u64(), along", "(l * 3).to_u64(), along"),
    ("load-too-long", FILES, "if n == bytes.len() { why = \"larger", "if n > bytes.len() { why = \"larger"),
    ("kept-try-exec", FILES, " && file.get(0, b\"TryExec\"[..]) is .None", ""),
    ("kept-notes", FILES, "if many && ix.notes.len() == told && ", "if many && "),
    ("kept-too-soon", FILES, " && mark.settled(began)", ""),
    ("kept-about", FILES, " ${t.lenient}\"", "\""),
    ("kept-few", FILES, " && found.len() >= scootlaunch.kept.WORTH", ""),
    ("kept-changed", KEPT, "changed: s.changed.ns }", "changed: 0 }"),
    ("kept-mark", KEPT, "if was != mark { return .None }", "if was.size != mark.size { return .None }"),
    ("kept-hash", KEPT, " || std.bytes.load_u64_le(old, 8) != std.hash.xxh64(old[HEAD..], 0)", ""),
    ("kept-other", KEPT, " || !old[HEAD..start].eq(k.new[HEAD..start])", ""),
    ("kept-path", KEPT, "if r.same(k.old, path) {", "let _ = r.same(k.old, path)\n        if true {"),
    ("kept-lost", KEPT, "            k.new.push_bytes(k.old[at..end])\n", ""),
    ("kept-flag", KEPT, "e.bus = flags & 2 != 0", "e.bus = flags & 1 != 0"),
    ("glow-tie", BAKE, "> c >> 4 { c + 1 }", "> c >> 4 { c }"),
    ("glow-dots", BAKE, "sixteenths(row, x + 3)]", "sixteenths(row, x + 2)]"),
    ("glow-green", BAKE, "(c >> 12 & 0xff00)", "(c >> 13 & 0xff00)"),
    ("glow-stride", BAKE, "(y - rect.y).to_u64() * stride", "(y - rect.y).to_u64() * bar"),
    ("glow-row-end", BAKE, "for k in 0..(end - x).to_u64() { out", "for k in 0..(end - x).to_u64() - 1 { out"),
    ("ground-kept-place", SCREEN, "(y - b.kept.y) * b.kept.w", "y * b.kept.w"),
    ("ground-not-kept", SCREEN, "if r.meet(b.kept) != r {", "if false {"),
    ("ground-made-place", SCREEN, "x: b.rect.x + r.x, y: b.rect.y + r.y", "x: r.x, y: r.y"),
    ("clock-not-back", SCREEN, "b.uncover(bake, b.layer.all(), mut damage)\n", "\n"),
    ("clock-whole-damage", SCREEN, "        damage = scootui.draw.geom.NONE\n    }", "    }"),
    ("card-let-go", SCREEN, "if s.bands[which].holds.card || s", "if s"),
    ("clock-not-let-go", SCREEN, "if s.bands[which].holds.card || s", "if true || s"),
    ("keys-never-late", KEYS, "k.later = .Done\n    let .Some(c)", "k.later = .Done\n    if !k.sparing { return }\n    let .Some(c)"),
    ("soft-lanes", SOFT, "[24, 16, 8, 0]", "[24, 8, 16, 0]"),
    ("soft-most", SOFT, "if most != 255 {", "if most > 255 {"),
    ("soft-tail-back", SOFT, "if back { n - 1 - i }", "if back { n - i - 2 }"),
    ("soft-light-keeps", SOFT, "dimmed4(under, full - alpha)", "dimmed4(under, full)"),
    ("soft-nearest", SOFT, "a * b + std.simd.u32x4.splat(128)", "a * b + std.simd.u32x4.splat(127)"),
    ("soft-corner-row", SOFT, "(v + s.blur).to_u64() * n", "v.to_u64() * n"),
    ("soft-rest", SOFT, "(ramp, s.edge[deep].to_u32())", "(ramp, s.edge[deep - 1].to_u32())"),
    ("soft-middle", SOFT, "std.num.min(n, s.blur + box.w - half)", "std.num.min(n, s.blur + half)"),
    ("soft-hole", SOFT, "l.thrown(s, r.rect, v, y, hole.1, l.width", "l.thrown(s, r.rect, v, y, hole.1 + 1, l.width"),
    ("soft-drop", SOFT, "bottom - 1 - y), r.covered(y))\n        l.thrown(s, r.rect", "bottom - y), r.covered(y))\n        l.thrown(s, r.rect"),
    ("fade-piece", SOFT, "from + i.to_i64(), steps", "i.to_i64(), steps"),
    ("fade-far-corner", SOFT, "|| from + i.to_i64() >= r.rect.w - r.radius ", ""),
    ("fade-corner", SOFT, "if r.bent(y) != 0 {", "if false {"),
    ("rows-place", "scootui/surface.blood", "let to = ((at.y * across + at.x) * 4).to_u64()", "let to = (at.y * across * 4).to_u64()"),
    ("rows-whole", "scootui/surface.blood", "at.w == across && stride == length {", "(stride == length || at.w * 2 > across) {"),
    ("rows-mapped", "scootui/surface.blood", "to + y * across.to_u64() * 4)", "to + y * length)"),
    ("rows-kept", "scootui/surface.blood", "sh.surfaces[n].buffers[i].file = -1", "sh.surfaces[n].buffers[i].file = b.file"),
    ("spare-dirty", "scootnotify/spares.blood", "old.pixels.clear()", "old.width = 0"),
    ("spare-small", "scootnotify/spares.blood", "l.pixels.len() >= need", "l.pixels.len() > 0"),
    ("spare-stays", "scootnotify/spares.blood", "else if now >= until { s.empty() }", "else if now >= until { s.until = .None }"),
    ("rim-bent", "scootui/draw/pieces.blood", "if y < top || y >= bottom {", "if false {"),
    ("rim-side", "scootui/draw/pieces.blood", "l.run(inner.rect.right(), r.rect.right() - bent, y, ink)", "l.run(inner.rect.right() + 1, r.rect.right() - bent, y, ink)"),
    ("stamp-clip", SOFT, "+ seen.x - x).to_u64()", ").to_u64()"),
    ("keys-still-sparing", KEYS, "    k.sparing = false\n", "    k.sparing = true\n"),
    ("blend-solid", BLEND, "load_u64_le(a, 16) & std.bytes.load_u64_le(a, 24) & SOLID == SOLID", "load_u64_le(a, 16) & SOLID == SOLID"),
    ("blend-clear", BLEND, "| std.bytes.load_u64_le(a, 16) | std.bytes.load_u64_le(a, 24) == 0", "| std.bytes.load_u64_le(a, 16) == 0"),
    ("blend-round", BLEND, "std.simd.u16x16.splat(128), std.simd.u16x16.splat(8))\n    let even = (d", "std.simd.u16x16.splat(127), std.simd.u16x16.splat(8))\n    let even = (d"),
    ("blend-stops", BLEND, "std.simd.u8x32.sat_add(s, bytes(share(d, left)))", "bytes(halves(s) + share(d, left))"),
    ("blend-weight", BLEND, "splat(8) & std.simd.u32x8.splat(254)", "splat(8) & std.simd.u32x8.splat(255)"),
    ("blend-carry", BLEND, " + (((upper & low) * rest + (lower & low) * part) >> by)", ""),
    ("blend-flat-row", BLEND, "upper.flat[i / STEP] is .Some(c) && lower.flat[i / STEP] == .Some(c)", "upper.flat[i / STEP] is .Some(c)"),
    ("blend-flat-end", BLEND, "next[7] - at[0] < 16 && ", ""),
    ("blend-edge", BLEND, "if at[0] < 0 || at[7] >= most {", "if at[0] < 0 || at[7] > most {"),
    ("blend-back", BLEND, "if back { one.len() - 8 - i } else { i }", "i"),
    ("turn-band-kept", PAINT, "    if p.band_at != top {", "    if p.band_at < 0 {"),
    ("turn-odd-rows", PAINT, "if back { even - rows } else { 0 }", "0"),
    ("turn-kept-row", PAINT, "{ std.mem.swap(mut p.upper, mut p.lower) }", "{ }"),
    ("turn-first-band", PAINT, "- ahead, 0)", "- ahead, 0 - BAND)"),
    ("turn-not-even", PAINT, "step_x == 65536 && step_y == 65536 &&", "step_x == 65536 &&"),
    ("blend-kept", BLEND, "            known = false\n", ""),
    ("blend-kept-end", BLEND, "(std.bytes.load_u64_le(d, 24) ^ under) == 0", "(std.bytes.load_u64_le(d, 16) ^ under) == 0"),
    ("pile-unasked", PAINT, "for (fd, last) in p.ends { if !scoot.sys.still_has(fd, last.to_u64()) {", "for (fd, last) in p.ends { if last < 0 {"),
    ("pile-stays", PAINT, "    p.piling = false\n", ""),
    ("ready-stale", PAINT, "    if p.ready != mine {", "    if p.ready is .None {"),
    ("pile-gap", PAINT, "        y = next\n", "        y = next + 1\n"),
    ("font-odd", FONT, "if t.at < free { return .None }", "if false { return .None }"),
    ("font-moved", FONT, "        size += t.len\n    }\n    let data", "        size += t.len + 1\n    }\n    let data"),
    ("copy-first-row", COPIES, "if rows == 0 {", "if line == 0 {"),
    ("copy-row-end", COPIES, "for k in 0..row.len() - i {", "for k in 0..row.len() - i - 4 {"),
    ("copy-column", COPIES, "            from_x = to_x\n", "            from_x = to_x + 1\n"),
]
top = tempfile.mkdtemp(prefix="blood-speed-plants-"); missed = []
try:
    subprocess.run(["cp", "-r", here + "/.", top + "/ws"], check=True)
    shutil.rmtree(top + "/ws/out", ignore_errors=True)
    env = dict(os.environ, BLOOD_DB=top + "/ws/.blood")
    def tests(path):
        package = path.split("/")[0]
        r = subprocess.run(["timeout", "300", "blood", "test", *TESTS[path].split(), "--timeout", "60"], cwd=top + "/ws/" + package, env=env, capture_output=True, text=True)
        return r.returncode, r.stdout + r.stderr
    wanted = [b for b in BUGS if not sys.argv[1:] or b[0] in sys.argv[1:]]
    for path in dict.fromkeys(b[1] for b in wanted):
        code, said = tests(path)
        if code: sys.exit("the tests of %s fail without a bug:\n%s" % (path, said[-1500:]))
    for name, path, old, new in wanted:
        file = top + "/ws/" + path; good = open(file).read()
        if good.count(old) != 1: sys.exit("%s: its place is there %d times" % (name, good.count(old)))
        open(file, "w").write(good.replace(old, new)); code, said = tests(path); open(file, "w").write(good)
        # One that does not compile proves nothing, nor does a full disk.
        failed = re.search(r"failed=[1-9]", said)
        how = "DOES NOT BUILD" if "rejected" in said else "caught" if code and failed else "DID NOT RUN" if code else "MISSED"
        if how != "caught": missed.append(name)
        print("%-20s %s" % (name, how), flush=True)
    print("%d planted, not caught: %s" % (len(sys.argv[1:]) or len(BUGS), " ".join(missed) or "none"))
finally: shutil.rmtree(top, ignore_errors=True)
sys.exit(bool(missed))
