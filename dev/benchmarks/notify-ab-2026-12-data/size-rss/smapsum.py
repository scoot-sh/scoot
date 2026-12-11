#!/usr/bin/env python3
"""Summarise a probe dump: per mapping Rss / Private_Clean / Private_Dirty / Anonymous."""
import sys, re
cur = None
rows = []
in_smaps = False
for line in open(sys.argv[1]):
    if line.startswith("## smaps") and "rollup" not in line:
        in_smaps = True; continue
    if line.startswith("## status"):
        in_smaps = False
    if not in_smaps:
        if line.startswith(("Rss", "Pss:", "Private", "Shared", "Anonymous")) and not line.startswith("Pss_"):
            print("rollup", line.strip())
        continue
    m = re.match(r"^([0-9a-f]+)-([0-9a-f]+) (\S+) (\S+) \S+ \S+\s*(.*)$", line)
    if m:
        cur = {"range": (int(m.group(1), 16), int(m.group(2), 16)), "perm": m.group(3), "name": m.group(5) or "[anon]"}
        rows.append(cur); continue
    k, _, v = line.partition(":")
    if cur is not None and v.strip().endswith("kB"):
        cur[k] = int(v.split()[0])
tot = {}
for r in rows:
    name = r["name"].split("/")[-1]
    if r.get("Rss", 0) == 0: continue
    print(f'{name[:28]:28} {r["perm"]} size={r["Size"]:6} rss={r["Rss"]:5} pclean={r.get("Private_Clean",0):5} pdirty={r.get("Private_Dirty",0):5} anon={r.get("Anonymous",0):5}')
    t = tot.setdefault(name, [0, 0, 0, 0])
    t[0] += r["Rss"]; t[1] += r.get("Private_Clean", 0); t[2] += r.get("Private_Dirty", 0); t[3] += r.get("Anonymous", 0)
print("--- by object: rss pclean pdirty anon")
for n, t in sorted(tot.items(), key=lambda x: -x[1][0]):
    print(f"{n[:40]:40} {t}")
