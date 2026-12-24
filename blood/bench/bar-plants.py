"""bar-plants.py DIR: breaks the bar's layout, looks, icons and outputs one way
at a time, in a copy of blood/ at DIR, and tells which of the breaks no test
sees. ONLY=text narrows it."""
import os, subprocess, sys, time

DIR = sys.argv[1]
BAR, KIT = "scootbar", "scootkit"
PLANTS = [
    (BAR, "region", "while y + rows < r && cut(r, y + rows) == by", "while y + rows < r && cut(r, y + rows) <= by + 1"),
    (BAR, "region", "(g.hi * o.width + o.device_width - 1) / o.device_width", "(g.hi * o.width) / o.device_width"),
    (BAR, "region", "if look.form != .Span || look.shadow != .None || look.alpha < 255 { return }", "if look.form != .Span || look.shadow != .None { return }"),
    (BAR, "chrome", "down: if bottom { 0 - down } else { down }", "down"),
    (BAR, "chrome", "top: if bottom { up } else { std.num.min(up, margin[0]) }", "top: up"),
    (BAR, "chrome", ".Chips => std.num.max(spacing, CHIP_GAP)", ".Chips => spacing"),
    (BAR, "layout", "right - wide[1]), left)", "right - wide[1]), 0)"),
    (BAR, "layout", "if was == item.section { plan.spacing } else { plan.apart }", "plan.spacing"),
    (BAR, "layout", "marked = marked || item.marked", "marked = item.marked"),
    (BAR, "layout", "for g in mut grounds { if g.hi > g.lo {", "for g in mut grounds { if g.hi > g.lo + plan.width {"),
    (BAR, "outputs", "!all.any({ q => q.module == p.module })", "true"),
    (BAR, "outputs", "for t in mut c.outputs.own { if t.stand.follow_gap { t.stand.margin = [gap; 4] } }", ""),
    (BAR, "outputs", "if listed { own.places = .Some(places) }", "if places.len() > 0 { own.places = .Some(places) }"),
    (BAR, "clock", "let there = home.at(seen)", "let there = home.at(0)"),
    (BAR, "painter", "        scootkit.depth.clear(mut p.tile)\n", ""),
    (BAR, "painter", "if at.place.hi <= span.lo || at.place.lo >= span.hi { continue }", "if at.place.lo < span.lo || at.place.hi > span.hi { continue }"),
    (KIT, "tile", "    while size - at >= 4 {\n        t.pixels.put_u32_le(at, pixel)\n        at += 4\n    }\n", ""),
    (KIT, "tile", "std.num.max(g.width - g.radius, t.span.lo)", "g.width - g.radius"),
    (KIT, "depth", "if u >= radius || v >= radius {", "if u >= radius && v >= radius {"),
    (KIT, "depth", "if all > gone { t.blend(x, y, share(all - gone, alpha), color) }", "t.blend(x, y, share(all, alpha), color)"),
    (KIT, "depth", "< 11.0 {", "< 21.0 {"),
    (KIT, "arc", "    if short > 1.0 {", "    if short > 9.0 {"),
    (KIT, "arc", "if s.large == s.clockwise {", "if s.large != s.clockwise {"),
    (KIT, "arc", "s.turn.to_f64() * (std.f64.PI / 180.0)", "s.turn.to_f64()"),
    (KIT, "art", "scan.blanks(d, i > 0)", "scan.blanks(d, false)"),
    (BAR, "png", "|| w > most || h > most", "|| w > most"),
    (BAR, "png", "if bytes.len() > MAX_FILE", "if false"),
    (BAR, "drawings", "s.0 == n && s.1.width == side", "s.0 == n"),
    (BAR, "config_icons", ".Microphone => c.microphone.art = art", ".Microphone => c.volume.art = art"),
]
only, seen, missed, other = os.environ.get("ONLY", ""), 0, [], []
for i, (package, name, old, new) in enumerate(PLANTS):
    if old == new or only not in f"{i} {package} {name} {old}":
        continue
    path = f"{DIR}/{package}/{name}.blood"
    whole = open(path).read()
    if whole.count(old) != 1:
        other.append(f"{i} {package}.{name}: {whole.count(old)} places for {old[:60]!r}")
        continue
    open(path, "w").write(whole.replace(old, new))
    t = time.time()
    try:
        # Every test of the bar, and of its kit: what is asked is whether any sees it.
        out = failed = ""
        for where in dict.fromkeys([package, BAR]):
            p = subprocess.run(["timeout", "400", "blood", "test", ".", "--timeout", "60"], cwd=f"{DIR}/{where}", capture_output=True, text=True)
            out += p.stdout + p.stderr
    finally:
        open(path, "w").write(whole)
    failed = [l for l in out.splitlines() if l.startswith(("scootbar.", "scootkit.")) and l.rstrip().endswith("native")]
    if failed:
        seen += 1
        print(f"{i} {package}.{name} seen by {len(failed)}: {failed[0].split(' (depth')[0]} ({time.time() - t:.0f} s)", flush=True)
    elif "refused=0" in out:
        missed.append(f"{i} {package}.{name}: {old[:70]!r}")
        print(f"{i} {package}.{name} MISSED {old[:70]!r}", flush=True)
    else:
        other.append(f"{i} {package}.{name}: does not compile: {out[:600]}")
print(f"{seen} seen, {len(missed)} missed, {len(other)} not tried", *missed, *other, sep="\n")
