# svg-hostile.py FOLDER PROBE [SIDES] [NAMES]: writes small files that were made to take long
# or much memory, draws each with svg-probe under 1 GB and 20 s, and says which took more
# than 50 ms of a processor (MOST_MS: another limit, for slower ones) or 32 MB at 48 pixels;
# larger ones may take longer. What the
# probe takes for a file with nothing in it is not counted.
import sys,os,subprocess,time,resource
D=sys.argv[1]; P0=sys.argv[2]; os.makedirs(D,exist_ok=True)
SIDES=sys.argv[3].split(',') if len(sys.argv)>3 else ['48']
only=[o for o in sys.argv[4].split(',') if o] if len(sys.argv)>4 else []
def svg(b): return "<svg viewBox='0 0 10 10'>"+b+"</svg>"
def laughs(first,n=7,k=10):
    s=first
    for i in range(1,n+1): s+="<g id='g%d'>%s</g>"%(i,("<use href='#g%d'/>"%(i-1))*k)
    return "<defs>"+s+"</defs><use href='#g%d'/>"%n
R="<rect width='9' height='9'/>"
C={}
C['plain-laughs']=svg(laughs("<rect id='g0' width='1' height='1'/>",10))
C['dash-endless']=svg("<path d='M0 0h1e-150' stroke='red' stroke-dasharray='1e-152' stroke-dashoffset='1'/>")
C['dash-endless2']=svg("<path d='M0 0h1e-150' stroke='red' stroke-dasharray='3e-152' stroke-dashoffset='.7'/>")
C['dash-endless3']=svg("<path d='M0 0h1e-12' stroke='red' stroke-dasharray='1.3e-15' stroke-dashoffset='.7e9'/>")
C['dash-parts']=svg("<path d='"+"M0 0h9"*3000+"' stroke='red' stroke-dasharray='.0005'/>")
C['dash-parts-round']=svg("<path d='"+"M0 0v9"*1000+"' stroke='red' stroke-linecap='round' stroke-width='9' stroke-dasharray='.0005'/>")
C['round-joins']=svg("<path d='M0 5"+"h9-9"*150000+"' fill='none' stroke='red' stroke-linejoin='round' stroke-width='1e4' transform='scale(1e3 1e-3)'/>")
C['round-joins-small']=svg("<path d='M0 5"+"h9-9"*150000+"' fill='none' stroke='red' stroke-linejoin='round' stroke-width='9'/>")
C['fill-many']=svg("<path d='M0 0"+"V9V0"*190000+"'/>")
C['fill-many-odd']=svg("<path fill-rule='evenodd' d='M0 0"+"L9 9 0 0"*120000+"'/>")
C['same-ids']=svg("<stop id='a'/>"*9500+laughs("<g id='g0' clip-path='url(#a)' mask='url(#a)'/>",7))
C['same-ids-long']=svg(("<stop id='"+"a"*85+"'/>")*9500+("<g clip-path='url(#"+"a"*85+")'/>")*9000)
C['sheet-long-paint-order']=svg("<style>#g0{paint-order:"+"x"*1000000+"}</style>"+laughs("<g id='g0'/>",7))
C['sheet-long-fill']=svg("<style>#g0{fill:"+"x"*1000000+"}</style>"+laughs("<g id='g0'/>",7))
C['gradient-blank']=svg("<linearGradient id='q' href='#z' x1='"+" "*1000000+"1'><stop/><stop offset='1' stop-color='red'/></linearGradient>"+laughs("<rect id='g0' width='1' height='1' fill='url(#q)'/>",7))
C['gradient-laughs']=svg("<linearGradient id='q'><stop/><stop offset='1' stop-color='red'/></linearGradient>"+laughs("<rect id='g0' width='1' height='1' fill='url(#q)'/>",7))
C['gradient-laughs-thin']=svg("<linearGradient id='q'><stop/><stop offset='1' stop-color='red'/></linearGradient>"+laughs("<path id='g0' d='M0 0h1v.01' fill='url(#q)'/>",7))
C['gradient-stops']=svg("<linearGradient id='q'>"+"<stop/>"*990+"<stop offset='1' stop-color='red'/></linearGradient>"+laughs("<path id='g0' d='M0 0h1v.01' fill='url(#q)'/>",7))
C['blur-thin']=svg("<filter id='f' x='0' y='0' width='.0001' height='1'>"+"<feGaussianBlur stdDeviation='1e9 0'/>"*31+"</filter>"+laughs("<rect id='g0' width='9' height='9' filter='url(#f)'/>",6))
C['blur-wide']=svg("<filter id='f'>"+"<feGaussianBlur stdDeviation='1e9'/>"*31+"</filter>"+laughs("<rect id='g0' width='9' height='9' filter='url(#f)'/>",6))
C['blur-tiny']=svg("<filter id='f'><feGaussianBlur stdDeviation='1e-200'/></filter><rect width='9' height='9' filter='url(#f)'/>")
C['blur-1.9']=svg("<filter id='f'>"+"<feGaussianBlur stdDeviation='.39'/>"*31+"</filter>"+laughs("<rect id='g0' width='9' height='9' filter='url(#f)'/>",6))
C['blend']=svg("<filter id='f'>"+"<feBlend in2='SourceGraphic' mode='multiply'/>"*31+"</filter>"+laughs("<rect id='g0' width='9' height='9' filter='url(#f)'/>",6))
C['matrix']=svg("<filter id='f'>"+"<feColorMatrix type='hueRotate' values='40'/>"*31+"</filter>"+laughs("<rect id='g0' width='9' height='9' filter='url(#f)' fill='url(#q)'/><linearGradient id='q'><stop/><stop offset='1' stop-color='red'/></linearGradient>",6))
C['inf-scale']=svg("<g transform='scale(1e5)'>"*62+"<path d='M0 0L5 5 0 9Z' stroke='red'/><rect width='9' height='9' stroke='red' stroke-width='3'/>"+"</g>"*62)
for a in ('scale(1e5 1e-5)','scale(1e9 1e-9)','scale(1e9)','scale(1e5)','scale(1e11)','skewX(89.999999)','scale(1e9 1)','matrix(1e9 1e-9 1e9 1e9 0 0)'):
    for n in (16,17,27,30,33,34,35,61,62,63,80):
        C['inf-%s-%d'%(a.replace(' ','_'),n)]=svg(("<g transform='%s'>"%a)*n+"<path d='M0 0L5 5 0 9Z' stroke='red' stroke-linejoin='round' fill='url(#q)' stroke-dasharray='1 2'/><circle r='3' stroke='red'/>"+"</g>"*n+"<radialGradient id='q' fx='.4'><stop/><stop offset='1' stop-color='red'/></radialGradient>")
C['deep-layers']=svg("<defs><clipPath id='c'>"+R+"</clipPath></defs>"+"<g clip-path='url(#c)'>"*22+R*2000+"</g>"*22)
C['nodes']=svg("<g/>"*19990)
C['defs-style-at']=svg("<g/>"*9000+"<linearGradient id='q'><stop/><stop offset='1' stop-color='red'/></linearGradient>"+"<path d='M0 0h1v1' fill='url(#q)'/>"*9000)
C['rules']=svg("<style>"+"".join(".a%d{fill:red}"%i for i in range(2000))+"</style>"+"<g class='a1 a2'/>"*18000)
C['rules-class']=svg("<style>"+"".join(".a%d{fill:red}"%i for i in range(2000))+"</style>"+("<g class='"+"b "*60+"'/>")*12000)
C['rules-says']=svg("<style>"+"*{"+"fill:#123;"*100000+"}</style>"+"<g/>"*19000)
C['entities']="<!DOCTYPE svg ["+"".join("<!ENTITY a%02d 'x'>"%i for i in range(64))+"]>"+svg("<g id='"+"&a63;"*380000+"'/>")
C['entity-grow']="<!DOCTYPE svg [<!ENTITY a '"+"M0 0h9"*20000+"'>]>"+svg("<path d='"+"&a;"*15+"' stroke='red' stroke-dasharray='.0005'/>")
C['points']=svg("<polyline points='"+"1 1 5 9 "*200000+"' stroke='red' stroke-linejoin='round' stroke-width='9'/>")
C['arcs']=svg("<path d='M0 0"+"a9 9 0 1 1 1 1a9 9 0 1 1-1-1"*20000+"' stroke='red' stroke-width='9'/>")
C['arcs-big']=svg("<path d='M0 0"+"a9 9 0 1 1 1 1a9 9 0 1 1-1-1"*3000+"' stroke='red' stroke-width='9'/>")
C['use-mask']=svg("".join("<mask id='m%d'>%s</mask>"%(i,("<rect width='9' height='9' mask='url(#m%d)'/>"%(i-1))*3) for i in range(1,20))+"<mask id='m0'>"+R+"</mask><rect width='9' height='9' mask='url(#m19)'/>")
C['bad-comment']="<svg>"+"<!-"*600000
C['many-doctype']="<!DOCTYPE svg ["+"<!ENTITY %"*200000
C['r-dash-loop']=svg("<path d='M0 0h1e-30' stroke='red' stroke-dasharray='6.485e-32' stroke-dashoffset='221.9629'/>")
import zlib,struct,base64
def png(w,h):
    raw=(b'\0'+b'\x11\x22\x33\x80'*w)*h
    ch=lambda k,d: struct.pack('>I',len(d))+k+d+struct.pack('>I',zlib.crc32(k+d))
    return base64.b64encode(b'\x89PNG\r\n\x1a\n'+ch(b'IHDR',struct.pack('>IIBBBBB',w,h,8,6,0,0,0))+ch(b'IDAT',zlib.compress(raw,9))+ch(b'IEND',b'')).decode()
P=png(1024,1024)
C['n-png-laughs']=svg(laughs("<image id='g0' width='9' height='9' href='data:image/png;base64,"+P+"'/>",5))
C['n-png-pattern']=svg("<pattern id='p' width='.1' height='.1'><image width='1' height='1' href='data:image/png;base64,"+P+"'/></pattern>"+laughs("<rect id='g0' width='9' height='9' fill='url(#p)'/>",6))
tl="<rect width='1' height='1' fill='red'/>"
C['n-pattern-laughs']=svg("<pattern id='p' width='.5' height='.5'>"+tl*5+"</pattern>"+laughs("<rect id='g0' width='9' height='9' fill='url(#p)'/>",7))
C['n-pattern-big']=svg("<pattern id='p' width='900' height='900' patternUnits='userSpaceOnUse' patternTransform='scale(99)'>"+tl+"</pattern>"+laughs("<rect id='g0' width='9' height='9' fill='url(#p)'/>",6))
C['n-pattern-nest']=svg("".join("<pattern id='p%d' width='.9' height='.9'>%s</pattern>"%(i,("<rect width='9' height='9' fill='url(#p%d)'/>"%(i-1))*4) for i in range(1,20))+"<rect width='9' height='9' fill='url(#p19)'/>")
C['n-pattern-dash']=svg("<pattern id='p' width='.5' height='.5'><path d='"+"M0 0h9"*3000+"' stroke='red' stroke-dasharray='.0005'/></pattern><rect width='9' height='9' fill='url(#p)'/>")
C['n-pattern-stops']=svg("<linearGradient id='q'>"+"<stop/>"*990+"<stop offset='1' stop-color='red'/></linearGradient><pattern id='p' width='.1' height='.1'><rect width='9' height='9' fill='url(#q)'/></pattern>"+laughs("<rect id='g0' width='9' height='9' fill='url(#p)'/>",6))
mk="<marker id='m' orient='auto'><path d='M0 0L3 1 0 3Z' fill='red'/></marker>"
C['n-marker-many']=svg(mk+"<path d='M0 0"+"L9 9 0 0"*50000+"' fill='none' style='marker:url(#m)'/>")
C['n-marker-still']=svg(mk+"<path d='M1 1"+"L1 1"*110000+"' fill='none' style='marker:url(#m)'/>")
C['n-marker-nest']=svg("<marker id='m0'><path d='M0 0h1v1' style='fill:red'/></marker>"+"".join("<marker id='m%d'><path d='M0 0%s' style='marker:url(#m%d)'/></marker>"%(i,"h1v1"*9,i-1) for i in range(1,30))+"<path d='M0 0h1v1h1v1' style='marker:url(#m29)'/>")
C['n-marker-pattern']=svg("<pattern id='p' width='.3' height='.3'>"+tl+"</pattern><marker id='m' orient='auto' overflow='visible'><path d='M0 0L3 1 0 3Z' fill='url(#p)' stroke='url(#p)' stroke-dasharray='.01'/></marker><path d='M0 0"+"L9 9 0 0"*20000+"' fill='none' style='marker:url(#m)'/>")
C['n-marker-ids']=svg("<g id='m'/>"*9500+"<marker id='m'>"+tl+"</marker><path d='M0 0"+"L9 9 0 0"*9000+"' style='marker:url(#m)'/>")
q=lambda t:"data:image/svg+xml,"+t.replace('%','%25').replace('#','%23').replace('<','%3C').replace("'",'%27').replace('&','%26')
inner=svg(laughs("<rect id='g0' width='1' height='1'/>",7))
C['n-image-laughs']=svg(laughs("<image id='g0' width='9' height='9' href='"+q(inner)+"'/>",6))
C['n-image-large']=svg("<image width='9' height='9' href='"+q(svg("<g/>"*15000))+"' id='g0'/>"+"<use href='#g0'/>"*5000)
e="<!DOCTYPE svg [<!ENTITY a '"+"M0 0h9"*3000+"'>]>"+svg("<path d='"+"&a;"*90+"'/>")
C['n-image-entity']=svg("<image width='9' height='9' id='g0' href='"+q(e)+"'/>"+"<use href='#g0'/>"*5000)
nn=svg(tl)
for _ in range(9): nn=svg("<image width='9' height='9' href='data:image/svg+xml;base64,"+base64.b64encode(nn.encode()).decode()+"'/>"*(1 if _>5 else 2))
C['n-image-nest']=nn
C['n-image-hostile']=svg("<image width='9' height='9' href='"+q(C['dash-parts'])+"'/>"*20)
C['n-attrs']=svg("<g "+" ".join("a%d=''"%i for i in range(60000))+"/>")
C['n-attr-dup']=svg("<path "+" ".join("x:href='#a'" for i in range(40000))+"/>")
C['n-ids-long']=svg("".join("<g id='%s%d'/>"%('a'*200,i) for i in range(2300)))
C['n-number-long']=svg("<rect id='g9' width='"+"0"*400000+"1' height='1'/>"+laughs("<use id='g0' href='#g9'/>",6))
C['n-gradient-number']=svg("<linearGradient id='z' x1='"+"0"*400000+"1'><stop/><stop offset='1' stop-color='red'/></linearGradient><linearGradient id='q' href='#z'><stop/><stop offset='1'/></linearGradient>"+laughs("<rect id='g0' width='1' height='1' fill='url(#q)'/>",6))
C['n-view-long']=svg("<symbol id='s' viewBox='0 0 1"+"0"*400000+" 1' preserveAspectRatio='"+"x"*50000+"'>"+tl+"</symbol>"+laughs("<use id='g0' href='#s'/>",6))
C['n-selectors']=svg("<style>"+"a,"*200000+"b{fill:red}</style>"+"<g/>"*5000)
C['n-clip-laughs']=svg("<clipPath id='c'>"+tl*50+"</clipPath>"+laughs("<rect id='g0' width='9' height='9' clip-path='url(#c)' mask='url(#k)'/>",6)+"<mask id='k'>"+tl*50+"</mask>")
for k in list(C):
    if len(C[k])>524288: del C[k]
def draw(f,side):
    was=resource.getrusage(resource.RUSAGE_CHILDREN)
    r=subprocess.run(['bash','-c','echo 1000 > /proc/self/oom_score_adj; ulimit -v 1000000; ulimit -t 20; exec time -f "%M" '+P0+' '+side+' 1 -'],input=f,capture_output=True,text=True,timeout=60)
    o=r.stdout.strip().split(' ',3); kb=int(r.stderr.strip().split()[-1]) if r.stderr.strip() else 0
    now=resource.getrusage(resource.RUSAGE_CHILDREN); ms=1000*(now.ru_utime+now.ru_stime-was.ru_utime-was.ru_stime)
    return ms if len(o)>2 else -1,kb,o[3] if len(o)>3 else 'exit %d %s'%(r.returncode,r.stderr[-200:])
def free():
    return int([l for l in open('/proc/meminfo') if l.startswith('MemAvailable')][0].split()[1])//1024
open(D+'/case.svg','w').write(svg('')); START=min(draw(D+'/case.svg','48')[0] for _ in range(5))
MOST=float(os.environ.get('MOST_MS') or 50)
worst=(0,"");most=(0,"");count=0;bad=0
for o in only:
    if not any(n.startswith(o) for n in C): bad+=1; print('BAD no file has a name that starts with "%s"'%o,flush=True)
for n,t in C.items():
    if only and not any(n.startswith(o) for o in only): continue
    f=D+'/case.svg'; open(f,'w').write(t)
    for side in SIDES:
        while free()<2500: time.sleep(3)
        ms,kb,why=draw(f,side)
        if ms>=0: ms=max(0,ms-START)
        # Some processors are half as fast as others, and which one is, changes: a slow file is
        # asked again on each. One that takes longer than MOST on the fastest never gets through.
        mine=sorted(os.sched_getaffinity(0))
        for i in range(max(24,len(mine))):
            if not (ms>MOST and int(side)<=48): break
            os.sched_setaffinity(0,{mine[i%len(mine)]}); m=draw(f,side)[0]
            if m>=0: ms=min(ms,max(0,m-START))
            time.sleep(.25)
        os.sched_setaffinity(0,mine)
        if ms>worst[0]: worst=(ms,n)
        if kb>most[0]: most=(kb,n)
        count+=1
        slow=ms<0 or kb>32768 or ms>MOST and int(side)<=48; bad+=slow
        if slow or os.environ.get('ALL'): print('%-26s side %-5s %7.1f ms %6d KB %7d bytes %s'%(n[:40],side,ms,kb,len(t),why),flush=True)
print(count,'files; slowest %.1f ms %s; most %d KB %s'%(*worst,*most))
if os.environ.get('ENDED'): open(os.environ['ENDED'],'w').write('played')
sys.exit(bad>0 or not count)
