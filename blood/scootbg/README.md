# scootbg: the wallpaper

An event only changes state; `settle()` then does whatever is next, and doing it twice changes nothing. Whose wish counts, what a screen does,
slideshows, hours and workspaces are cores without I/O.

**The daemon never holds a pixel.** A child (`--draw`) downloads, decodes and scales into shared memory that the daemon hands to the
compositor unmapped; another (`--play`) plays a transition; a third (`--keep`) writes the state. A decoder that crashes costs a child.

Otherwise than Rust, on purpose: JPEG gives libjpeg's pixels, Rust's are up to 4 levels off. A section that names a missing workspace
picture is refused at once by name. A workspace that was cleared and set again is listed last. Rust's debugging variables
(`SCOOTBG_DEBUG_*`) are left out.
