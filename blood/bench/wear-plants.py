#!/usr/bin/env python3
"""wear-plants.py BLOOD_DIR [TEXT]: puts one bug after the other into a COPY of
blood/ and sees whether the tests of that package notice. Run with blood on PATH.
Every bug is built from nothing: Blood 0.0.22 may give back old code when an edit
only swaps two things, which would hide a bug or keep the one before it."""
import os, shutil, subprocess, sys, tempfile
top = os.path.abspath(sys.argv[1]); only = sys.argv[2] if len(sys.argv) > 2 else ''
C, L, G, B = 'scootctl/looks/', 'scoot-look/', 'scootlaunch/looks/', 'scootbar/'
PLANTS = [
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
caught = lived = unfit = 0
for path, old, new, what, *more in PLANTS:
    if only not in path + ' ' + what: continue
    p = f'{top}/{path}'; was = open(p).read()
    if was.count(old) < 1: print(f'gone    {path}: {what}'); unfit += 1; continue
    try:
        open(p, 'w').write(was.replace(old, new, 1))
        new_home = tempfile.mkdtemp(prefix='plant-', dir=os.path.dirname(top)); clean = dict(os.environ, HOME=new_home, BLOOD_DB=new_home + '/db')
        subprocess.run(['blood', 'pkg', 'fetch'], cwd=top, env=clean, capture_output=True)
        r = subprocess.run(['blood', 'test', '.', '--timeout', '30'], cwd=f'{top}/{path.split("/")[0]}', env=clean, capture_output=True, text=True, timeout=900); said = r.stdout + r.stderr
    finally: open(p, 'w').write(was); shutil.rmtree(new_home, ignore_errors=True)
    lines = said.splitlines(); by = [l.split(' (depth')[0] for l, n in zip(lines, lines[1:]) if n.startswith('  fail')]
    if 'refused=0' not in said and not by: unfit += 1; print(f'unfit   {path}: {what}\n' + '\n'.join(l for l in lines if 'refused' in l)[:400])
    elif by: caught += 1; print(f'caught  {path}: {what} -- {by[0]}')
    elif r.returncode: caught += 1; print(f'caught  {path}: {what} (hangs or dies)')
    else: lived += 1; print(f'LIVED   {path}: {what}')
    sys.stdout.flush()
print(f'{caught} caught, {lived} lived, {unfit} do not fit')
