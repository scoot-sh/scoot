#!/usr/bin/env python3
"""svgfuzz.py SVG_PROBE: icons with random damage, for SECONDS_EACH (60) from SEED. ICONS:
folders of real ones, with ":" between; else those of XDG_DATA_DIRS. A few small ones that
use much of SVG are always among them. What fails is kept in KEEP."""
import os, random, re, shutil, sys, time
import limits
R = random.Random(limits.SEED); SECS = float(os.environ.get('SECONDS_EACH') or 60)
KEEP = os.environ.get('KEEP') or '/tmp/hostile-kept'; os.makedirs(KEEP, exist_ok=True); HERE = limits.folder('fuzz')
def svg(inside): return "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 10 10'>" + inside + '</svg>'
BLUE = '<linearGradient id="q"><stop/><stop offset="1" stop-color="blue"/></linearGradient>'
OWN = [svg(x) for x in (
    BLUE + '<rect width="9" height="9" rx="2" fill="url(#q)" stroke="red" stroke-width=".5" stroke-dasharray="1 .5"/>',
    '<radialGradient id="q" fx=".4"><stop/><stop offset="1" stop-color="red"/></radialGradient><circle cx="5" cy="5" r="4" fill="url(#q)" opacity=".5"/>',
    '<filter id="f"><feGaussianBlur stdDeviation=".4"/><feOffset dx="1" dy="1"/><feBlend in2="SourceGraphic" mode="multiply"/></filter><path d="M1 1h7v7z" filter="url(#f)"/>',
    '<clipPath id="c"><circle cx="5" cy="5" r="3"/></clipPath><mask id="m"><rect width="5" height="9" fill="#fff"/></mask><g clip-path="url(#c)" mask="url(#m)"><path d="M0 0a9 9 0 1 1 1 1c3 4 5-6 2-2s1 1 2 2z"/></g>',
    '<style>.a{fill:#123;stroke:#f00}</style><symbol id="s" viewBox="0 0 4 4"><path class="a" d="M0 0L3 1 0 3Z" stroke-linejoin="round"/></symbol><use href="#s" width="4" height="4" transform="rotate(30)"/>',
    '<pattern id="p" width=".3" height=".3"><rect width="1" height="1" fill="red"/></pattern><marker id="k" orient="auto"><path d="M0 0L3 1 0 3Z"/></marker><path d="M1 1L9 5 1 9" fill="url(#p)" marker-end="url(#k)"/>',
)]
def icons():
    roots = [d for d in os.environ.get('ICONS', '').split(':') if d] or [d + '/icons' for d in os.environ.get('XDG_DATA_DIRS', '').split(':') if d]
    return sorted(d + '/' + f for r in roots for d, _, fs in os.walk(r) for f in fs if f.endswith('.svg') and not os.path.islink(d + '/' + f))
found = icons(); src = []; rich = list(OWN)
for p in R.sample(found, min(len(found), 12000)):
    try: t = open(p, errors='replace').read()
    except OSError: continue
    if len(t) > 60000: continue
    if re.search('filter|mask|clip-path|<use|radialG|dasharray|image/png|<symbol', t): rich.append(t)
    elif len(src) < 800: src.append(t)
src = src or rich
NUM=['0','-0','1e9','-1e9','1e-9','1e-300','1e300','.5','-1','100%','-100%','1e-152','999999999','0.0001','NaN','1 1 1','','1e5 1e-5']
TAG=["<use href='#%s'/>","<g clip-path='url(#%s)'>","</g>","<g filter='url(#%s)'>","<g mask='url(#%s)'>","<g transform='scale(1e9)'>","<g transform='rotate(45) skewX(80)'>","<g opacity='.5'>","<feGaussianBlur stdDeviation='3'/>","<rect width='100%%' height='100%%' fill='url(#%s)' stroke='red' stroke-dasharray='1 .1' stroke-width='5' stroke-linejoin='round'/>","<clipPath id='%s'>","</clipPath>","<feBlend in2='SourceGraphic' mode='screen'/>","<feOffset dx='1e9' dy='-3'/>"]
def mutate(t):
    for _ in range(R.choice([1,1,2,3,5,9,20])):
        k=R.randrange(9)
        if k==0:
            m=list(re.finditer(r'-?\d*\.?\d+',t))
            if m: a=R.choice(m); t=t[:a.start()]+R.choice(NUM)+t[a.end():]
        elif k==1 and t: i=R.randrange(len(t)); t=t[:i]+chr(R.randrange(1,127))+t[i+1:]
        elif k==2 and t: i=R.randrange(len(t)); j=min(len(t),i+R.randrange(1,60)); t=t[:i]+t[j:]
        elif k==3 and t: i=R.randrange(len(t)); j=min(len(t),i+R.randrange(1,400)); n=R.choice([1,2,5,40]); t=t[:j]+t[i:j]*n+t[j:]
        elif k==4:
            m=list(re.finditer(r'<[^>]*>',t)); ids=re.findall(r'id="([^"]+)"',t) or ['a']
            if m:
                g=R.choice(TAG); g=g%R.choice(ids) if '%s' in g else g.replace('%%','%'); a=R.choice(m); t=t[:a.end()]+g+t[a.end():]
        elif k==5:
            m=list(re.finditer(r'<[a-zA-Z][^>]*/?>',t))
            if len(m)>1: a=R.choice(m); b=R.choice(m); t=t[:a.end()]+b.group(0)+t[a.end():]
        elif k==6:
            ids=re.findall(r'id="([^"]+)"',t)
            m=list(re.finditer(r'#[\w-]+',t))
            if ids and m: a=R.choice(m); t=t[:a.start()]+'#'+R.choice(ids)+t[a.end():]
        elif k==7:
            o=R.choice(rich); m=list(re.finditer(r'<[a-zA-Z][^>]*/>',o)); n=list(re.finditer(r'>',t))
            if m and n: i=R.choice(n).end(); t=t[:i]+R.choice(m).group(0)+t[i:]
        elif k==8:
            m=list(re.finditer(r'[\w-]+="[^"]*"',t))
            if len(m)>1: a=R.choice(m); b=R.choice(m); t=t[:a.start()]+a.group(0).split('=')[0]+'='+b.group(0).split('=',1)[1]+t[a.end():]
    return t
def draw(files, side, out='-', seconds=60):
    return limits.Ran([sys.argv[1], str(side), '1', out], seconds, given='\n'.join(files).encode())
def keep(f, name): to = f'{KEEP}/svg-{limits.SEED}-{len(faults)}-{name}.svg'; shutil.copy(f, to); return to
faults = []; total = drawn = 0; slowest = 0; end = time.time() + SECS
while time.time() < end and len(faults) < 20:
    fs = []
    for i in range(150):
        f = f'{HERE}/{i}.svg'; fs.append(f)
        with open(f, 'w', errors='replace') as o: o.write(mutate(R.choice(rich if R.random() < .7 else src)))
    side = R.choice([16, 16, 48, 256]); out = HERE + '/px' if side == 16 else '-'; r = draw(fs, side, out); said = r.said.splitlines()
    if r.code != 0 or len(said) != len(fs):
        was = len(faults)
        for f in fs:
            q = draw([f], side, '-', 10)
            if q.code != 0: faults.append(f'exit {q.code} at {side}: {q.said[:200]!r}, {keep(f, side)}')
        if len(faults) == was: faults.append(f'150 files together at {side}: exit {r.code}, but none alone: {r.said[-200:]!r}')
        continue
    for l, f in zip(said, fs):
        _, _, ns, why = l.split(' ', 3); ms = int(ns) / 1e6; total += 1; drawn += why == 'ok'; slowest = max(slowest, ms)
        if ms > 1500: faults.append(f'{ms:.0f} ms at {side}, {keep(f, side)}')
    if out != '-':
        b = open(out, 'rb').read(); alpha = b[3::4]
        if len(b) != 1024 * len(fs) or any(x > y for c in (0, 1, 2) for x, y in zip(b[c::4], alpha)): faults.append('a color is stronger than its alpha')
if os.environ.get('ICONS') and not found: faults.append('there are no icons in ICONS')
if total and not drawn: faults.append('not one was drawn')
limits.case(f'seed {limits.SEED}', lambda: (faults, f'{total} files of {len(found)} icons, {drawn} drawn, the slowest {slowest:.0f} ms'))
limits.finish()
