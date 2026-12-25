# scootui: apps with a surface

What the launcher, the notifications, the lock and the login screen share. `Shell` (`shell`, `surface`, `seat`) is one value with
the outputs, surfaces, scales, frame pacing, keyboard and pointer; the app reads `News` and matches it. To draw,
`shell.open(id, changed)` says which rectangle this buffer lacks, `put` copies it, `show` commits.
`bench/layer-probe` is a whole app in 60 lines.

What comes to a pointer at rest is not pointed at: `News.Pointer` says whether a hand `moved` it there. A press counts
either way; light, hints, cards that wait and the row of a list are for a pointer that moved. The bar has the same rule in
its own `pointer`.

| Files | What |
|---|---|
| `keyboard`, `repeat`, `list` | keymaps, dead keys, Caps Lock; key repeat; a list's selection |
| `fonts`, `fontconfig` | the one font finder: by option, file, family, then the usual ones |
| `icons` | icon themes; SVG by `scoot-svg` |
| `cover` | what the lock and the login screen put on each output, and which part of it is owed |
| `frost`, `frost_watch` | the wallpaper daemon's blurred pictures behind a surface |
| `draw/` | text, outlines, panels, fields, rows, shadows and motion, on the CPU |

Fonts: no variable CFF (CFF2), and no letters put together of two, which only old CFF fonts have. Large CFF fonts of several parts
(Noto CJK) are read, but none was at hand to try: those of nixpkgs are variable CFF.

**Fonts made to be too much.** A font may come with a look, and the lock draws with it. Glyphs name other glyphs, so 864 bytes
can ask for ten million, and variations move every point thousands of times. So `draw/budget` counts a glyph's parts, points and
moves from its headers before any is read:

- A glyph beyond the budget is a box, and the app says so in one line of its log. A font whose small letters or digits are
  beyond it is not taken, and the next is.
- The budget is 256 parts, 16,384 points, 262,144 moves, 128 KB to fetch and 8 deep. The most in 744 faces was 52, 4,261,
  37,740, 11 KB and 5.
- `bench/font-bombs.py` makes 14 such fonts: each is refused or drawn in under 12 ms of processor time, read whole or bit by bit. The real `scootlock`,
  beside a checker that asks no PAM, locks with each, refuses a wrong password and takes the right one.
- `bench/font-probe` draws every letter of a font: 177,794 letters of 81 files (DejaVu, Inter, JetBrains Mono) are the
  same to the pixel as before the budget. Nerd Fonts and Noto were not at hand.

**Why not `pkg/ui`**: of three ways to draw the launcher this one opened in about half the time of the other that needs no
GPU and built three times as fast (2e77d97ef, where the trial is). Look again when `pkg/ui` lets a layer of ours stand in for its
Wayland host. A GPU painter would come in behind `draw`, never beside it; a key costs under a millisecond on the CPU, so
the panels gain little.
