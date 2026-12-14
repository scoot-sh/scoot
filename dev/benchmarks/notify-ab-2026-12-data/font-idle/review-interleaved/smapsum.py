import sys,re
# usage: smapsum.py file...  -> per category Rss/Pss/Anon (kB)
for fn in sys.argv[1:]:
    cats={}
    cur=None
    sec=False
    for line in open(fn):
        if line.startswith('## smaps') and not line.startswith('## smaps_rollup'): sec=True; continue
        if line.startswith('## status'): sec=False
        if not sec: continue
        m=re.match(r'^([0-9a-f]+)-([0-9a-f]+) (\S+) \S+ \S+ \S+\s*(.*)$',line)
        if m:
            path=m.group(4).strip(); perms=m.group(3)
            if 'scootnotify' in path: c='exe:'+perms
            elif 'DejaVu' in path or '.ttf' in path: c='font'
            elif path=='[heap]': c='heap'
            elif path=='': c='anon-mmap'
            elif path.startswith('['): c=path
            elif 'memfd' in path or '/dev/shm' in path or 'wayland' in path: c='shm'
            else: c='lib'
            cur=cats.setdefault(c,[0,0,0])
            continue
        mm=re.match(r'^(Rss|Pss|Anonymous):\s+(\d+)',line)
        if mm and cur is not None:
            cur[['Rss','Pss','Anonymous'].index(mm.group(1))]+=int(mm.group(2))
    print(fn.split('/')[-1], ' '.join(f"{k}={v[0]}/{v[1]}/{v[2]}" for k,v in sorted(cats.items())))
