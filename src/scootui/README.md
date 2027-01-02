# scootui: apps with a surface

What the launcher, the notifications, the lock and the login screen share. `Shell` (`shell`, `surface`, `seat`) is one value with
the outputs, surfaces, scales, frame pacing, keyboard and pointer; the app reads `News` and matches it. To draw,
`shell.open(id, changed)` says which rectangle this buffer lacks, `put` copies it, `show` commits.
`bench/probes/layer-probe` is a whole app in 60 lines.

What comes to a pointer at rest is not pointed at: `News.Pointer` says whether a hand `moved` it there. A press counts
either way; light, hints, cards that wait and the row of a list are for a pointer that moved. The bar has the same rule in
its own `pointer`.

| Files | What |
|---|---|
| `keyboard`, `repeat`, `list` | keymaps, dead keys, Caps Lock; key repeat; a list's selection |
| `fonts`, `fontconfig` | the one font finder: by option, file, family, then the usual ones |
| `spare` | letters that an app's font lacks, from the machine's other fonts |
| `icons` | icon themes; SVG by `scoot-svg` |
| `portrait` | small pictures of other programs' windows, while an app wants them |
| `cover` | what the lock and the login screen put on each output, and which part of it is owed |
| `frost`, `frost_watch` | the wallpaper daemon's blurred pictures behind a surface |
| `draw/` | text, outlines, panels, fields, rows, shadows and motion, on the CPU |

Fonts: TrueType and CFF, plain or variable (CFF2), alone or several in a file, whose other weights, italic and cut for large sizes
are found by their names inside. Only letters put together of two, which old CFF fonts have, are not drawn. Outlines are read as
letters are drawn when nobody can write the file (a Nix store), else all at once.

**Letters the font lacks.** Rust draws a box for them unless the bar's `fallback-fonts` names a font. Here the first such letter
has `spare` look through the machine's font folders, by name (a plain sans first; for Chinese, Japanese and Korean a CJK
font, in the form that `LC_ALL`, `LC_CTYPE` or `LANG` asks for), and what was drawn with a box is drawn again. `fallback-fonts` goes first. A text takes on 8 fonts at the most, and makes 16 searches a minute that
find nothing; one through 1,000 files takes some 4 ms. Of Noto CJK's 33 MB a card reads 0.6 MB. The notifications let these fonts go
between cards, remember which they were, and keep their own open. `bench/speed/spare-letters.py` sees it in the bar, the launcher and the
notifications, the scene `wide` of `bench/lock/greet-scenes.sh` at the login.

**Emoji.** `draw/cluster` says which characters are one letter (a family, a flag, a skin), and whatever measures, breaks or cuts
text steps by those. The first emoji has `spare` open a font of pictures: one called after emoji, else any that has a smile. Its
glyphs are PNGs (`CBDT`, `sbix`: `draw/pictures`) or shapes with gradients (`COLR` 0 and 1: `draw/painted`), since Debian, Arch and Nix
ship Noto as the one and Fedora as the other; of `GSUB` only ligatures are read (`draw/joins`). They stay in the
file but for their lists of characters and glyphs (Noto's pictures 70 KB, its shapes 380), and a drawn one is kept like a letter. A new one
takes 0.8 ms as a picture and 1.2 ms as shapes, the worst of Noto's 4,012 15 ms at 20 pixels. What an emoji may cost is counted whether anything of it is seen or not: 16,384
knots, 32 deep, 8,192 reads, and some 6 million pixels, with outlines and gradients in the same coin; past that it is a box. What
axes would move in `COLR` is not read, nor `SVG`.

**Fonts made to be too much.** A font may come with a look, and the lock draws with it. Glyphs name other glyphs, so 864 bytes
can ask for ten million, and variations move every point thousands of times. So `draw/budget` counts a glyph's parts, points and
moves from its headers before any is read:

- A glyph beyond the budget is a box, and the app says so in one line of its log. A font whose small letters or digits are
  beyond it is not taken, and the next is.
- The budget is 256 parts, 16,384 points, 262,144 moves, 128 KB to fetch and 8 deep. The most in 744 faces was 52, 4,261,
  37,740, 11 KB and 5.
- A CFF letter is a program: 100,000 steps, 10 routines deep, 48 numbers waiting (513 in CFF2), then it is a box.
- `bench/lock/font-bombs.py` makes 22 such fonts: each is refused or drawn in under 12 ms of processor time, read whole or bit by bit. The real `scootlock`,
  beside a checker that asks no PAM, locks with each, refuses a wrong password and takes the right one.
- `bench/probes/font-probe` draws every letter of a font: 177,794 letters of 81 files (DejaVu, Inter, JetBrains Mono) are the
  same to the pixel as before the budget. Nerd Fonts were not at hand.
- With Noto Sans and Serif CJK of nixpkgs (CFF2, 33 and 58 MB) the bar, the launcher and the notifications draw some 900 letters
  of all kinds as Rust's do, to the pixel, in regular and bold.

**Why not `pkg/ui`**: of three ways to draw the launcher this one opened in about half the time of the other that needs no
GPU and built three times as fast (2e77d97ef, where the trial is). Look again when `pkg/ui` lets a layer of ours stand in for its
Wayland host. A GPU painter would come in behind `draw`, never beside it; a key costs under a millisecond on the CPU, so
the panels gain little.
