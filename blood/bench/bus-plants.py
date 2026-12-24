"""bus-plants.py DIR: breaks the D-Bus modules one way at a time, in a copy at
DIR, and tells which of the breaks no test sees. ONLY=text narrows it."""
import os, subprocess, sys, time

DIR = sys.argv[1]
A, G, M, B = "asking", "gate", "media", "bluetooth"
T, S, N, R, I, H, C = "tray", "tray_serve", "tray_menus", "tray_menu", "tray_icon", "tray_theme", "bus_config"
PLANTS = [
    (A, ".Out(at) | .OutAgain(at) => .OutAgain(at)", ".Out(at) | .OutAgain(at) => .Out(at)"),
    (A, "if a is .Out(at) { a = .Failed(at) }", "if a is .Out(at) { a = .Due(.Some(at)) }"),
    (A, "{ t + GAP }", "{ t }"),
    (A, ".Failed(at) => .Due(.Some(at))\n        .Out(at) | .OutAgain", ".Failed(at) => .Failed(at)\n        .Out(at) | .OutAgain"),
    (G, "a.len() < b.len()\n}", "a.len() <= b.len()\n}"),
    (M, "if m.players[i].owner.view_of().eq(owner) { return }", ""),
    (M, "        m.ids += 1\n        let old", "        let old"),
    (M, "if !c.is(e.m.sender, dbus.BUS) || !c.is", "if !c.is"),
    (M, "if m.players.any({ p => p.owner.view_of().eq(owner) }) { return", "if false { return"),
    (M, "|| !m.players[i].met { continue }", "{ continue }"),
    (M, "find_index({ w => !w.evicted })", "find_index({ w => true })"),
    (M, "if status == .Playing || m.players[i].status == .Playing {", "if status == .Playing {"),
    (M, "if m.scratch.len() == from { m.scratch.truncate(before) }", ""),
    (M, "if m.parsed.stale { m.players[i].asking.mark() } else", "if false { m.players[i].asking.mark() } else"),
    (M, "if out == LOOKUPS { break }", ""),
    (M, ".Owner(n) => m.lookups.retain { l => l.num != n }", ".Owner(_) => {}"),
    (M, "m.skipped = .Some(c.now)", ""),
    (M, "if a != b { return a }", ""),
    (M, "c.now - at < SKIP_GAP", "c.now - at <= SKIP_GAP"),
    (M, "was.is_some() != next.is_some()", "false"),
    (M, "m.players[i].asking.answered()", "m.players[i].asking.failed()"),
    (B, "if b.owner.view_of().eq(owner) { return }", ""),
    (B, "b.round += 1", ""),
    (B, 'c.is(e.m.path, "/") || c.is(e.m.path, dbus.bluez.ROOT)', "c.is(e.m.path, dbus.bluez.ROOT)"),
    (B, "if last { .Broken } else { .Due(now + scootbar.asking.GAP, true) }", ".Due(now + scootbar.asking.GAP, true)"),
    (B, "if b.all is .Broken { b.all", "if false { b.all"),
    (B, "if c.is(e.m.sender, b.owner) && c.is(e.m.signature, \"a{sv}\")", "if c.is(e.m.signature, \"a{sv}\")"),
    (B, "if b.owner.len() == 0 || !c.is(e.m.sender, b.owner) { return }", "if b.owner.len() == 0 { return }"),
    (B, "b.devices[i].id = devices[k].id", ""),
    (B, "whole && o.device && b.devices[i].name.len() == 0", "false"),
    (B, "b.devices[i].charge = .None", ""),
    (B, "c.out.bool(!b.adapters[0].powered)", "c.out.bool(b.adapters[0].powered)"),
    (T, "if t.keeping { announce(mut c, \"StatusNotifierItemRegistered\", id) }", ""),
    (T, "from_it >= MAX_PER_SERVICE", "from_it > MAX_PER_SERVICE"),
    (T, "|| i.registrant.view_of().eq(registrant) { from_it", "{ from_it"),
    (T, "if unique { t.items[at].asking.mark() } else", "t.items[at].asking.mark()\n    if unique {} else"),
    (T, "&& t.parsed.attention_icon is .Some(s) && s.len() > 0", "&& t.parsed.attention_icon is .Some(s)"),
    (T, "i.scaled.clear()\n    true", "true"),
    (T, "if !ids.any({ x => x.view_of().eq(t.items[i].id) }) { t.drop(mut c, i) }", ""),
    (T, "if t.menu.item == gone.num { t.menu.open = false }", ""),
    (T, "let shown = t.items[i].shown()\n    let icons", "let shown = false\n    let icons"),
    (S, "if t.hosts.len() >= MAX_HOSTS || t", "if t"),
    (S, "if t.keeping || t.keeper.len() == 0 || !t.keeper.view_of().eq(sender) { return }", "if t.keeping { return }"),
    (S, "(!exact || t.items[i].path.view_of().eq(path))", "true"),
    (S, "let old = std.mem.replace(mut t.items[i].num, t.nums)", "let old = t.items[i].num"),
    (S, "if x < 0 || side <= 0 || x % wide >= side { return .None }", "if x < 0 || side <= 0 { return .None }"),
    (S, "if s.qt { 120 } else { -1 }", "if s.qt { 120 } else { 1 }"),
    (S, "        t.keeping = false\n        t.follow(mut c, new)", "        t.follow(mut c, new)"),
    (S, "dbus.is_path(said) } else", "true } else"),
    (N, "if owed { t.menu.asking.mark() }", ""),
    (N, "if !t.menu.alive(i) || t.menu.opens(i) { return false }", "if !t.menu.alive(i) { return false }"),
    (N, "if !c.is(e.m.sender, t.menu.owner) { return }", ""),
    (R, "if r.level > hidden { continue }", ""),
    (R, "    m.shorten()\n", ""),
    (R, "level = m.rows[i].level\n    }\n    let end", "level = 0\n    }\n    let end"),
    (R, "if label[i] == '_' { i += 1 }", ""),
    (I, "premultiply(argb[i + 3], a)", "argb[i + 3]"),
    (I, "side(kept[at]) <= side(p)", "side(kept[at]) < side(p)"),
    (I, "if ratio > 1.0 { ratio } else { 1.0 }", "1.0"),
    (I, "let (left, top) = ((n - dw) / 2, (n - dh) / 2)", "let (left, top): (u64, u64) = (0, 0)"),
    (I, "std.num.min(over, 255)", "over"),
    (I, "if column < from || column >= to { continue }", "if column < t.span.lo || column >= to { continue }"),
    (H, 'if !where_is(fd.borrow().raw_fd()).starts_with(inside) { return .None }', ""),
    (H, 'if dir[at..end].eq(b"..") { return false }', ""),
    (H, " | std.os.o_nofollow()", ""),
    (H, "|| w > MAX_SIDE || h > MAX_SIDE", ""),
    (M, "MAX_PLAYERS {\n        // The oldest", "MAX_PLAYERS + 1 {\n        // The oldest"),
    (T, "&& dbus.item.read(d, mut t.parsed) { t.take(i, d) }", "{ let _ = dbus.item.read(d, mut t.parsed)\n t.take(i, d) }"),
    (S, "t.items[i].asking = t.items[i].asking.anew()", ""),
    (I, "t.weights[i] / total", "t.weights[i]"),
    (H, "s.kind is .File", "true"),
    (H, "std.os.O_NONBLOCK | ", ""),
    (C, "c.media.own = [c.arts", "let _ = [c.arts"),
    (C, "1, 4096", "0, 4096"),
]
only, seen, missed, other = os.environ.get("ONLY", ""), 0, [], []
for i, (name, old, new) in enumerate(PLANTS):
    if old == new or only not in f"{i} {name} {old}":
        continue
    path = f"{DIR}/scootbar/{name}.blood"
    whole = open(path).read()
    if whole.count(old) != 1:
        other.append(f"{i} {name}: {whole.count(old)} places for {old[:60]!r}")
        continue
    open(path, "w").write(whole.replace(old, new))
    t = time.time()
    try:
        tests = "scootbar." + (name if name not in (A, S, N, R) else {A: ""}.get(name, "tray"))
        p = subprocess.run(["timeout", "150", "blood", "test", ".", "-k", tests, "--timeout", "20"], cwd=f"{DIR}/scootbar", capture_output=True, text=True)
    finally:
        open(path, "w").write(whole)
    out = p.stdout + p.stderr
    failed = [l for l in out.splitlines() if l.startswith("scootbar.") and "native" in l]
    if failed:
        seen += 1
        print(f"{i} {name} seen by {len(failed)}: {failed[0].split(' (depth')[0]} ({time.time() - t:.0f} s)", flush=True)
    elif "refused=0" in out:
        missed.append(f"{i} {name}: {old[:70]!r}")
        print(f"{i} {name} MISSED {old[:70]!r}", flush=True)
    else:
        other.append(f"{i} {name}: does not compile: {out[:600]}")
print(f"{seen} seen, {len(missed)} missed, {len(other)} not tried", *missed, *other, sep="\n")
