# scoot-svg: icons

Draws the SVG files of icon themes, written from the specification, because Blood's `pkg/svg` has no clips, masks, filters or round
gradients. `scootsvg.draw(file, side)` gives pixels or says why not.

What themes use was counted in all of Adwaita, breeze and Papirus. Drawn: shapes, strokes, dashes, all gradients, `use`, clips, masks,
the filters for color, blur, offset, flood, composite, blend, merge and drop shadow, patterns, markers, and a PNG
or an SVG inside. **Left out**: text (6 files; Rust shows none either), `vector-effect` (6), other filters, JPEG inside, and CSS selectors other than `*`, a name, a class and an id.

**Icons are foreign files.** Nothing outside the file is read. One `Budget` for each drawing counts work and memory: every list
that grows and every walk over one asks it first, also inside patterns, markers and inner drawings. A file that asks for more is
refused, and the launcher shows the letter and logs `icon PATH: too much work`. `bench/launch/svg-hostile.py` draws 137 files made to take
long: at 16 and 48 pixels none took more than 43 ms or 22 MB (92c852b54). At 256 the slowest took 0.28 s, since Adwaita's
`user-trash-full` needs most of that budget there.

Held against resvg 0.50, which Rust uses, at nine sizes from 16 to 128 (514106820, `bench/launch/svg-icons.py`): of 52,385 files at most 131
differ at one size, all but 15 of them because Rust looks at four lines in a pixel and loses what is thinner; Blood looks at eight.
