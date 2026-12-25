# scoot-svg: icons

Draws the SVG files of icon themes, written from the specification, because Blood's `pkg/svg` has no clips, masks, filters or round
gradients. `scootsvg.draw(file, side)` gives pixels or says why not.

What themes use was counted in all of Adwaita, breeze and Papirus. Drawn: shapes, strokes, dashes, all gradients, `use`, clips, masks,
the filters for color, blur, offset, flood, composite, blend, merge and drop shadow, and a PNG inside. **Left out**: text (6 files),
patterns, markers, `vector-effect` (6), other filters, JPEG or SVG inside, and CSS selectors other than `*`, a name, a class and an id.

**Icons are foreign files.** Nothing outside the file is read. It may have 2 MB of text, 20,000 elements, 256 levels, 400,000 line
ends, 24 layers and a fixed amount of work; past that it is refused.

Held against resvg 0.50, which Rust uses, at nine sizes from 16 to 128 (514106820, `bench/svg-icons.py`): of 52,385 files at most 131
differ at one size, all but 15 of them because Rust looks at four lines in a pixel and loses what is thinner; Blood looks at eight.
