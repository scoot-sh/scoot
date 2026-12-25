# scootui: apps with a surface

What the launcher, the notifications, the lock and the login screen share. `Shell` (`shell`, `surface`, `seat`) is one value with
the outputs, surfaces, scales, frame pacing, keyboard and pointer; the app reads `News` and matches it. To draw,
`shell.open(id, changed)` says which rectangle this buffer lacks, `put` copies it, `show` commits.
`bench/layer-probe` is a whole app in 60 lines.

| Files | What |
|---|---|
| `keyboard`, `repeat`, `list` | keymaps, dead keys, Caps Lock; key repeat; a list's selection |
| `fonts`, `fontconfig` | the one font finder: by option, file, family, then the usual ones |
| `icons` | icon themes; SVG by `scoot-svg` |
| `cover` | what the lock and the login screen put on each output, and which part of it is owed |
| `frost`, `frost_watch` | the wallpaper daemon's blurred pictures behind a surface |
| `draw/` | text, outlines, panels, fields, rows, shadows and motion, on the CPU |

Fonts: no variable CFF (CFF2), and no letters put together of two, which only old CFF fonts have. Large CFF fonts of several parts
(Noto CJK) are read, but none was at hand to try.

**Why not `pkg/ui`**: of three ways to draw the launcher this one opened in about half the time of the other that needs no
GPU and built three times as fast (2e77d97ef, where the trial is). Look again when `pkg/ui` lets a layer of ours stand in for its
Wayland host. A GPU painter would come in behind `draw`, never beside it; a key costs under a millisecond on the CPU, so
the panels gain little.
