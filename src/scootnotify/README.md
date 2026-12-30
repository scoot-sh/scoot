# scootnotify: notifications

| About | Files |
|---|---|
| A notification comes | `arrival`, `note`, `picture`, `markup`: a Notify call read within limits |
| What is shown and kept | `desk`, `ids`, `rules`: one value, events in, decisions out; `quiet`, `hours` |
| The cards | `rows`, `stack`, `tether`, `ages` say where everything is, for painting, pointer and keyboard alike; `screen`, `paint`, `shown`, `art`, `motion`, `grip`, `aim`, `behind` (frost) |
| The center | `pane`, `panel`, `panel_paint`, `drawer`, `nav`, `glide`, `stow` |
| The bar | `feed` counts for its bell; `toast`, `toaster`, `bells`, `marker` |
| Its rim | `daemon`, `main`, `refused`; `service` on the bus, `request` on the control socket |

While a hand is on the cards, the surface keeps its height and takes input at the pixel under the pointer: the compositor
would else say that the pointer left, and the time of the cards would run on.

The history is in memory, as in Rust; only the file that sets ids aside is on disk. There is no inline reply, as in Rust. Solid cards give
the compositor no opaque region, as Rust's. 12 control connections at once, where Rust takes 16.
