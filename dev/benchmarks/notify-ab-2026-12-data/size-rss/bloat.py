#!/usr/bin/env python3
"""Size breakdown of an unstripped ELF by crate and by function.

usage: bloat.py BINARY [TOPN]
Reads `nm -S --size-sort --demangle=rust` text symbols (t/T/w/W) and
rodata (r/R), attributes each to a crate by the first path segment
(generic impls `<a::B as c::D>::f` go to the impl's self type crate, as
cargo-bloat does), and prints totals.
"""
import collections
import re
import subprocess
import sys

binary = sys.argv[1]
topn = int(sys.argv[2]) if len(sys.argv) > 2 else 40
out = subprocess.run(
    ["nm", "-S", "--size-sort", "--demangle=rust", binary],
    capture_output=True, text=True, check=True,
).stdout

text = collections.Counter()
rodata = collections.Counter()
fns = []
total_text = 0
for line in out.splitlines():
    parts = line.split(" ", 3)
    if len(parts) < 4:
        continue
    _, size, kind, name = parts
    size = int(size, 16)
    k = kind.lower()
    name_s = name.lstrip("<&*").lstrip("(").strip()
    m = re.match(r"([A-Za-z_][A-Za-z0-9_]*)::", name_s)
    crate = m.group(1) if m else ("[C/std-asm]" if not name.startswith("<") else "[other]")
    if k in ("t", "w"):
        text[crate] += size
        total_text += size
        fns.append((size, crate, name))
    elif k in ("r", "d", "b"):
        rodata[crate] += size

print(f"text symbols total: {total_text}")
print("\n== .text by crate")
for c, s in text.most_common(40):
    print(f"{s:>9} {100*s/total_text:5.1f}%  {c}")
print("\n== data/rodata symbols by crate")
for c, s in rodata.most_common(15):
    print(f"{s:>9}  {c}")
print(f"\n== top {topn} functions")
for s, c, n in sorted(fns, reverse=True)[:topn]:
    print(f"{s:>8}  {n[:150]}")
