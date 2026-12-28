---
title: Images and color
description: "Colors, image formats, fit modes, filters, and what scale each output draws at."
---

Show a color or an image, fitted your way, drawn at each output's real device pixels.

## Colors and images

**Colors** are `#rrggbb`, six hex digits in either case; quote them, since
the shell reads `#` as a comment. No `#rgb` shorthand, no alpha (a
wallpaper is opaque). **Anything not starting with `#` is an image**: a
path, or an `http://` or `https://` URL
([below](./from-url.md#a-wallpaper-from-a-link)); a file whose name
starts with `#` is given as `./#name.png`. A path must be valid UTF-8.

PNG, JPEG, GIF and WebP are read, told apart by content, not by name.
Transparency is shown over the fill color, and EXIF orientation is
applied. An animated image shows its first frame, up to 64 frames and 64
MiB of frames; past that the `set` is refused, and `--no-animate` shows
the first frame as a still instead (until a restart, which checks the caps
again). Images of more pixels than 16384×16384 are refused, and of more than
8192×8192 if they are a GIF, a WebP, an interlaced PNG or a JPEG other than the
usual baseline kind (a progressive one, say).

`--mode` fits the image to each output:

| `--mode` | |
|---|---|
| `fill` (default) | cover the output, cropping what overflows, centered |
| `fit` | all of it, as large as fits, centered, the rest in `--fill` |
| `stretch` | the output's size, whatever the aspect |
| `center` | unscaled, centered: cropped if larger, the rest in `--fill` |
| `tile` | unscaled, repeated from the top-left corner |

`--fill '#rrggbb'` is the color around a fitted or centered image (default
`#000000`), `--filter lanczos3|catmull-rom|bilinear|nearest` the scaling
filter (default `lanczos3`; `nearest` keeps pixel art hard). `--mode`,
`--fill` and `--filter` with a color are a usage error. Outputs of one
size showing one image share one buffer's memory (about 33 MB at 4K). A
side longer than 65536 pixels cannot be scaled: such a strip shows with
`fill`, `center` or `tile`, and is a drawing error with `fit` or
`stretch`.

## Scale

**Images are drawn at each output's real device pixels, fractional scales
included**, on a compositor with `wp_fractional_scale_v1` and
`wp_viewporter` (scoot, sway, and most others), so an image the size of
the output with `--mode center` comes out exact to the pixel. Without
those protocols it is drawn at the next integer scale and the compositor
scales it down: sharp, but not pixel-exact.
