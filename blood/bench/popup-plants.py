"""popup-plants.py DIR: breaks the bar's popups one way at a time, in a copy at
DIR, and tells which of the breaks no unit test sees. NUMBERS="3 14" narrows it."""
import os, subprocess, sys, time

DIR = sys.argv[1]
S, H, L, D, T, P, C, J, O, M = "sheet", "sheet_hand", "sheet_plan", "slide", "tip", "pops", "sheet_paint", "network_join", "toast", "tray_menu"
K, W, Y = "../scootkit/depth", "../scootkit/wire", "../scootkit/sys"
PLANTS = [
    (S, "if s.rows.len() >= MAX_ROWS || from >= MAX_WORDS", "if s.rows.len() > MAX_ROWS || from >= MAX_WORDS"),
    (S, "scootkit.text.whole(s.words, std.num.min(s.words.len(), MAX_WORDS), s.words.len())", "std.num.min(s.words.len(), MAX_WORDS)"),
    (S, "while n / by >= 10", "while n / by > 10"),
    (H, "if value == was { return .None }", ""),
    (H, "if h.held != .Nothing { return .None }\n    let .Some(row) = p.hit", "let .Some(row) = p.hit"),
    (H, "&& p.hit(x, y + h.scroll) == Option<u64>.Some(row) {", "{"),
    (H, "std.num.max(std.num.min(to, p.slack()), 0)", "std.num.max(to, 0)"),
    (H, "h.scroll = to\n    h.held = .Nothing", "h.scroll = to"),
    (H, "if next is .None && (h.on is .None || i > (h.on ?? 0))", "if h.on is .None || i > (h.on ?? 0)"),
    (H, "if h.held == .Nothing && h.on is .Some(row) { used", "if h.on is .Some(row) { used"),
    (H, ".Knob(row, std.num.min(value, most))", ".Knob(row, value)"),
    (H, "h.scroll = std.num.min(h.scroll, p.slack())", ""),
    (H, "s.rows[row].presses()) { h.on = .None }", "true) { h.on = .None }"),
    (L, "if row < p.rows { .Some(row.to_u64()) }", "if row <= p.rows { .Some(row.to_u64()) }"),
    (L, "x < p.frame || x >= p.width - p.frame ||", ""),
    (L, "(along * most + wide / 2) / wide", "along * most / wide"),
    (D, ".New => .Gone\n        .Coming(_)", ".New => .Going(now)\n        .Coming(_)"),
    (D, "if bottom { down } else { 0.0 - down }", "if bottom { 0.0 - down } else { down }"),
    (D, "!t.active() || now >= start", "now > start"),
    (D, ".Going(start) => t.eased(start, now)", ".Going(start) => 1.0 - t.eased(start, now)"),
    (T, "if h.state != .Away { h.state = .Spent(spot) }", ""),
    (T, "if was { .Hide } else { .Nothing }\n        }\n        .Waiting", ".Nothing\n        }\n        .Waiting"),
    (T, "if now < due { return .Nothing }", ""),
    (T, "return if space > from { space } else if fits > from { fits }", "return if fits > from { fits }"),
    (T, "if into.rows.len() >= MAX_LINES ||", "if into.rows.len() > MAX_LINES ||"),
    (P, "l.wire.uint(1 | 8)", "l.wire.uint(1)"),
    (P, "    l.drop(x.popup, 0)\n    l.drop(x.role, 0)", "    l.drop(x.role, 0)\n    l.drop(x.popup, 0)"),
    (P, "    l.drop(place, 0)\n", ""),
    (P, "if x.keyboard != 0 { if p.seat_version >= 3 { l.drop(x.keyboard, 0) } else { l.turn(x.keyboard, .Dead) } }", ""),
    (P, "if !p.all[i].dirty || !p.all[i].ready { continue }", "if !p.all[i].dirty { continue }"),
    (P, "if !x.buffers[0].busy { 0 } else if !x.buffers[1].busy { 1 } else { return true }", "if !x.buffers[0].busy { 0 } else { 1 }"),
    (P, "    x.buffers[slot].busy = true\n", ""),
    (P, "if b.shown.row(x.now, k) && x.visible(k)", "if x.seen.row(x.now, k) && x.visible(k)"),
    (P, "s.look != t.look || s.y != t.y || s.hand.scroll", "s.look != t.look || s.hand.scroll"),
    (P, " || (s.hand.pressed() == me) != (t.hand.pressed() == me)", ""),
    (P, "            p.all[i].waits = false\n", ""),
    (P, "if p.all[i].life.moves() { p.all[i].dirty = true }", ""),
    (P, "if x.life.moves() && !x.waits {", "if !x.waits {"),
    (P, "    p.all = []\n    p.spare = scootbar.sheet.Sheet {}\n", ""),
    (P, "if p.all[i].clear() != clear { p.all[i].forget(mut l) }", ""),
    (P, "b.shared.unmap()\n", ""),
    (P, "if areas == x.clicks { return }", ""),
    (P, "if x.ready { return }\n", ""),
    (P, "asks.0 > size.0 || asks.1 > size.1 || (canvas", "(canvas"),
    (J, "if !w.nets.heard.any({ h => h.ssid == ssid })", "if false"),
    (J, "        stop(mut w.joining)\n", ""),
    (J, "    w.picks.clear()\n", ""),
    (O, "%  (muted)", "% (muted)"),
    (K, "if next == under || alpha == 255", "if true"),
    (K, "        while end - at >= 16 {", "        while end - at > 0 {"),
    (K, "            under = next\n", ""),
    (K, "if x >= inside.lo && x < inside.hi { x = inside.hi }", "if x >= inside.lo && x <= inside.hi { x = inside.hi + 1 }"),
    (K, "std.num.min(whole.lo, t.span.hi) {", "std.num.min(whole.lo - 1, t.span.hi) {"),
    (W, "{ passing[done + n].at } else { length }", "{ length } else { length }"),
    (W, "if p.whose == .Given { std", "if true { std"),
    (W, "if p.whose == .Given { std", "if false { std"),
    (W, "        w.along.clear()\n        for i", "        for i"),
    (W, "            w.along.clear()\n        } else", "        } else"),
    (W, "        done += n\n", ""),
    (W, "whose: .Lent })\n    w.flush()?", "whose: .Lent })"),
    (Y, "m.control.put_u64_le(0, 16 + n * 4)", "m.control.put_u64_le(0, 20)"),
    (Y, "16 + (n + 1) / 2 * 8", "16 + n / 2 * 8"),
]
only, seen, missed, other = os.environ.get("NUMBERS", "").split(), 0, [], []
for i, (name, old, new) in enumerate(PLANTS):
    if only and str(i) not in only:
        continue
    path = f"{DIR}/scootbar/{name}.blood"
    whole = open(path).read()
    if whole.count(old) != 1:
        other.append(f"{i} {name}: {whole.count(old)} places for {old[:60]!r}")
        continue
    open(path, "w").write(whole.replace(old, new))
    t = time.time()
    failed, refused = [], ""
    package = "scootkit" if name.startswith("../scootkit/") else "scootbar"
    try:
        for tests in {S: ["scootbar.sheet"], H: ["scootbar.sheet"], L: ["scootbar.sheet"], D: ["scootbar.slide", "scootbar.pops"], J: ["scootbar.network"], O: ["scootbar.toast"], K: ["scootkit.depth"], W: ["scootkit.wire"], Y: ["scootkit.wire"]}.get(name, [f"scootbar.{name}"]):
            p = subprocess.run(["timeout", "150", "blood", "test", ".", "-k", tests, "--timeout", "20"], cwd=f"{DIR}/{package}", capture_output=True, text=True)
            out = p.stdout + p.stderr
            failed += [l for l in out.splitlines() if l.startswith(package + ".") and "native" in l]
            if "refused=0" not in out:
                refused = out[:600]
            if failed:
                break
    finally:
        open(path, "w").write(whole)
    if failed:
        seen += 1
        print(f"{i} {name} seen: {failed[0].split(' (depth')[0]} ({time.time() - t:.0f} s)", flush=True)
    elif refused:
        other.append(f"{i} {name}: does not compile: {refused}")
    else:
        missed.append(f"{i} {name}: {old[:70]!r}")
        print(f"{i} {name} MISSED {old[:70]!r}", flush=True)
print(f"{seen} seen, {len(missed)} missed, {len(other)} not tried", *missed, *other, sep="\n")
