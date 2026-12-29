#!/usr/bin/env bash
# Every pointer shape at 15 sizes in 3 colors, drawn by the Rust compositor's
# own code and by scoot-cursor, compared byte for byte. Of 36 million bytes 293 are off by
# up to 4 levels of 255; more than that is wrong.
#
#   cursor-shapes.sh RUST_TREE DIR      (../rust-now.sh OUT sources: OUT/sources)
set -eu
here=$(cd "$(dirname "$0")" && pwd); rust=$1; dir=$2
mkdir -p "$dir/src"
cp -r "$rust/crates/scoot/src/compositor/cursor" "$here/../probes/cursor-shapes/main.rs" "$dir/src/"
# All it takes from smithay is two names.
cat > "$dir/src/smithay.rs" << 'END'
pub mod utils { #[derive(Clone, Copy, Debug)] pub struct Logical; #[derive(Clone, Copy, Debug)] pub struct Point<N, K> { pub x: N, pub y: N, k: std::marker::PhantomData<K> }
impl<K> From<(i32, i32)> for Point<i32, K> { fn from(p: (i32, i32)) -> Self { Point { x: p.0, y: p.1, k: std::marker::PhantomData } } } }
pub mod input { pub mod pointer { #[non_exhaustive] pub enum CursorIcon { Default, ContextMenu, Help, Pointer, Progress, Wait, Cell, Crosshair, Text, VerticalText, Alias, Copy, Move, NoDrop, NotAllowed, Grab, Grabbing, EResize, NResize, NeResize, NwResize, SResize, SeResize, SwResize, WResize, EwResize, NsResize, NeswResize, NwseResize, ColResize, RowResize, AllScroll, ZoomIn, ZoomOut, DndAsk, AllResize } } }
END
(cd "$rust" && nix develop -c bash -c "cd '$dir/src' && rustc --edition 2024 -O --crate-type rlib --crate-name smithay smithay.rs -o ../libsmithay.rlib && rustc --edition 2024 -O main.rs -A warnings --extern smithay=../libsmithay.rlib -o ../rust")
(cd "$here/../probes/cursor-shapes" && blood build --release -o "$dir/blood")
echo "rust:  $("$dir/rust" "$dir/rust.raw")"
echo "blood: $("$dir/blood" "$dir/blood.raw")"
[ -s "$dir/rust.raw" ] && [ "$(stat -c %s "$dir/rust.raw")" = "$(stat -c %s "$dir/blood.raw")" ] || { echo "they drew other sizes, or nothing"; exit 1; }
ls -l "$dir"/*.raw | awk '{print $5, $9}'
cmp -l "$dir/rust.raw" "$dir/blood.raw" | awk '{ a = strtonum("0" $2); b = strtonum("0" $3); d = a > b ? a - b : b - a; n++; if (d > m) m = d } END { print n + 0, "bytes differ, by at most", m + 0; exit n > 1000 || m > 4 }'
