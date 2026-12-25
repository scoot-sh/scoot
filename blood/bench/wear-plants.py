#!/usr/bin/env python3
"""wear-plants.py BLOOD_DIR [TEXT]: puts each bug into a copy of blood/ of its own
and sees whether the tests of that package notice. Run with blood on PATH. JOBS says
how many at once, ROOM where their copies go. Every bug is built from nothing, by
scripts/blood-fresh, and every package once without one. LIST names a file with
other bugs, such as bench/svg-plants.py, and PART=2/5 does the second fifth."""
import concurrent.futures, os, shutil, subprocess, sys, tempfile
top = os.path.abspath(sys.argv[1]); FRESH = os.environ.get('FRESH') or top + '/../scripts/blood-fresh'; only = sys.argv[2] if len(sys.argv) > 2 else ''
C, L, G, B = 'scootctl/looks/', 'scoot-look/', 'scootlaunch/looks/', 'scootbar/'
PLANTS = [
  ('scootkit/area.blood', 'd * (1.0 - left - right)', 'd * (1.0 - left)', 'an edge over two pixels covers too much'),
  ('scootkit/area.blood', 'if down { tall } else { -tall }', 'tall', 'an edge that goes up winds as one that goes down'),
  ('scootkit/area.blood', 'if ay < 0.0 { ax - ay * slope } else { ax }', 'ax', 'an edge that starts above the square keeps its x'),
  (C + 'parcel.blood', 'members.len() > 4 * MOST_FILES', 'members.len() > 4000 * MOST_FILES', 'no room is kept for folders: a flood of them'),
  (C + 'parcel.blood', 'if header.kind is .Regular && header.size > MOST_IMAGE', 'if header.kind is .Directory && header.size > MOST_IMAGE', 'a huge file is read before it is refused'),
  (C + 'parcel.blood', '.Symlink => fail no("refused: ${rel} is a symlink: ${ONLY}")', '.Symlink => continue', 'a symlink in a tar file is passed over in silence'),
  (C + 'parcel.blood', "folder && raw[156] == '5'", "folder && raw[156] == '4'", 'a folder may say that it has bytes'),
  (C + 'parcel.blood', "folder && raw[156] != '5'", "folder && raw[156] == '4'", 'a file whose name ends in a slash is a folder'),
  (C + 'parcel.blood', 'if inside || bytes.len() % 512 != 0', 'if bytes.len() % 512 != 0', 'a file cut at a block is taken as whole'),
  (C + 'parcel.blood', '        scootctl.Failed { why } => fail no(why)\n', '', 'why a file is refused is lost'),
  (C + 'parcel.blood', r'header.path.replace("\\", "/")', 'header.path.clone()', 'a backslash is left as part of a name'),
  (C + 'repository.blood', '"120000"', '"120001"', 'a symlink in a repository is taken for a file'),
  (C + 'saves.blood', '0x8000', '0x10000', 'a folder that is gone is watched on'),
  (L + 'layer.blood', 'if r == .Bar && notes.len() > 0', 'if r == .Bar && notes.len() > 1', 'the bar takes a file with one fault'),
  (L + 'layer.blood', '|| (s.key == "colors.hover" && users("colors.accent"))', '', "a look's hover stays under the user's accent"),
  (L + 'layer.blood', 'if !s.starts_with("/") { return .Some("must be an absolute path") }', '', 'a font path may be relative'),
  (L + 'layer.blood', '.Dangling\n        }', '.Absent\n        }', 'a dangling link is taken for no look'),
  (L + 'shift.blood', 'i > 0 && {', 'i > 99 && {', 'ink fades through the gray it is lost in'),
  (L + 'shift.blood', 'if t <= 0.0 { w.from } else { w.to }', 'if t < 1.0 { w.to } else { w.from }', 'a fade ends where it began'),
  (L + 'shift.blood', 'alpha: near(low + (high - low) * t)', 'alpha: w.to.alpha', 'how much of a color there is jumps'),
  (B + 'fade.blood', 'if now >= w.end()', 'if now > w.end() + STEP * 99', 'a fade never ends'),
  (B + 'fade.blood', 'std.num.min(now + STEP, std.num.max(w.end(), now))', 'now + STEP', 'the end comes a step late'),
  (B + 'fade.blood', 'if !both { for i in ALWAYS..ALL { old[i] = new[i] } }', '', 'colors of states fade in from nothing'),
  (B + 'fade.blood', 'dim: w.color(4), urgent: w.color(5)', 'dim: w.color(5), urgent: w.color(4)', 'two colors change places while they fade'),
  (B + 'worn.blood', 'options.retain { o => o.key != option && o.key != drawn }', 'options.retain { o => o.key != option }', "the built-in bar's drawing stays beside a look's glyph"),
  (B + 'worn.blood', 'has(root, key) || has(root, "${key}-path") || has(root, "${key}-image")', 'has(root, key)', "a look's glyph joins the user's picture"),
  (B + 'modules.blood', '    m.volume.settings = c.volume.clone()\n', '', "the sound keeps the last look's icon"),
  (B + 'modules.blood', '    m.look_at_scripts(c)\n}\n\npriv fn Modules.runs', '    m.open(c)\n}\n\npriv fn Modules.runs', 'a look starts the modules anew'),
  (B + 'sheet_paint.blood', '(below >> (k * 8).to_u32() & 0xff) * (255 - card[3])', '(below >> (k * 8).to_u32() & 0xff) * 0', 'the shadow is cut out of the corners'),
  (B + 'pops.blood', 'o.left != was.left || o.anchor.y', 'o.anchor.y', 'a popup stays when the bar moves along its surface'),
  (B + 'pops.blood', '|| o.anchor.y != was.anchor.y ||', '||', 'a popup stays when the bar moves down its surface'),
  (B + 'screen.blood', 'o.width > 0 && [height, ends] != o.asked', 'o.width > 0 && height != o.asked[0]', 'a popup does not wait for a bar that gets narrower'),
  ('scootkit/timing.blood', 't.kind != .None && t.ms > 0', 't.kind != .None', 'motion of no length'),
  ('scootkit/timing.blood', 'elapsed >= t.ms.to_u64()', 'elapsed > t.ms.to_u64()', 'motion is over one step late'),
  (G + 'model.blood', 'if k == 0 { card } else if k <= card { k - 1 } else { k }', 'if k == 0 { card } else if k < card { k - 1 } else { k }', 'a wallpaper is offered twice and one not at all'),
  (G + 'model.blood', '    m.focus = to\n    m.wall = 0\n', '    m.focus = to\n', "the next look wears the last one's wallpaper row"),
  (G + 'model.blood', 'while n > 0 && m.query[n] & 0xc0 == 0x80 { n -= 1 }', '', 'half a character is left in the filter'),
  (G + 'place.blood', 'std.num.clamp(r.wall - rows / 2, 0, r.walls - rows)', 'std.num.max(r.wall - rows / 2, 0)', 'rows run past the last wallpaper'),
  (G + 'place.blood', 'if i == focus { p.first } else { 0 }', 'p.first', 'a click takes another wallpaper'),
  (G + 'trial.blood', '&& had.choice == c { return }', '&& false { return }', 'pressing the same key again puts a trial off'),
  (G + 'trial.blood', 'if c == w.worn { .None } else { c }', 'c', 'what is worn is tried again'),
  (G + 'ask.blood', '"cancel" | "close" => .Cancel', '"cancel" => .Cancel', 'close is not known'),
  (G + 'sample.blood', 'if bytes.len() - from < len { return .None }', '', 'a cut pixel map is read past its end'),
  (G + 'behind.blood', '|| name.contains("/")', '', 'a picture outside the folder is shown'),
  (G + 'inks.blood', 'std.num.clamp(floor, FROSTED, 255)', 'FROSTED', 'the pane lets through more than words can stand'),
]
if os.environ.get('LIST'): exec(open(os.environ['LIST']).read())
if os.environ.get('PART'): PLANTS = PLANTS[int(os.environ['PART'].split('/')[0]) - 1::int(os.environ['PART'].split('/')[1])]

def plant(p):
    path, old, new, what = p
    package = path.split('/')[0]
    # Short, as sockets of the tests lie in there: their paths end at 107 bytes.
    with tempfile.TemporaryDirectory(prefix='p', dir=os.environ.get('ROOM')) as room:
        shutil.copytree(top, room + '/blood', ignore=shutil.ignore_patterns('.blood'))
        name = f'{room}/blood/{path}'; was = open(name).read()
        if was.count(old) < 1: return 'gone', what, path
        open(name, 'w').write(was.replace(old, new, 1))
        try: r = subprocess.run([FRESH, 'blood', 'test', '.', '--timeout', '30'], cwd=f'{room}/blood/{package}', env=dict(os.environ, TMPDIR=os.environ.get('ROOM') or '/tmp'), capture_output=True, text=True, timeout=1500)
        except subprocess.TimeoutExpired: return 'caught', what, 'hangs'
    said = r.stdout + r.stderr; lines = said.splitlines()
    by = [l.split(' (depth')[0] for l, n in zip(lines, lines[1:]) if n.startswith('  fail')]
    by = [b for b in by if b not in fails.get(package, [])]
    if not old and by: return 'BROKEN', package, by
    if by: return 'caught', what, by[0]
    if 'refused=0' not in said: return 'unfit', what, '\n'.join(l for l in lines if 'refused' in l)[:400]
    # Where a test fails anyway, a failure says nothing.
    return ('caught', what, 'hangs or dies') if r.returncode and package not in fails else ('LIVED', what, path)


# A test that fails without a bug, too, sees none.
fails = {}
todo = [p for p in PLANTS if only in p[0] + ' ' + p[3]]
clean = {p[0].split('/')[0]: (p[0], '', '', 'no bug') for p in todo}
with concurrent.futures.ThreadPoolExecutor(int(os.environ.get('JOBS', '1'))) as pool:
    for package, (end, _, by) in zip(clean, list(pool.map(plant, clean.values()))):
        if end == 'BROKEN': fails[package] = by
        print(f"{'passes' if end == 'LIVED' else end}  {package} without a bug{'' if end == 'LIVED' else ': ' + str(by)}", flush=True)
    ends = []
    for p, (end, what, by) in zip(todo, pool.map(plant, todo)):
        ends.append(end); print(f'{end:7} {p[0]}: {what} -- {by}', flush=True)
print(f"{ends.count('caught')} caught, {ends.count('LIVED')} lived, {len(ends) - ends.count('caught') - ends.count('LIVED')} do not fit")
