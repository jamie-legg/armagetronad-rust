"""A master server and its game servers on 127.0.0.1, all answering after the same delay.

master.py log seconds [servers=110] [delay_ms=40]: port 4640 is the master, 127.0.1.x:4534 are the servers; one in eleven
never answers. The log says when each question came, so any client can be timed from outside. The last line printed has the
seconds from the first word to the master until: the list was received, half and all of the living servers had answered.
"""
import socket,struct,sys,time,heapq,select
log,secs=open(sys.argv[1],'w'),float(sys.argv[2]); N=int(sys.argv[3]) if len(sys.argv)>3 else 110; D=(float(sys.argv[4]) if len(sys.argv)>4 else 40)/1000
now=time.perf_counter; t0=now()
def note(*a):
    ev.setdefault(a[0],now()-t0) if a[0]!='ask' else None
    print('%.4f'%(now()-t0),*a,file=log,flush=True)
def I(v): return [v&65535,(v>>16)&65535]
def T(s):
    b=s.encode('latin1')+b'\0'; o=[len(b)]
    for i in range(0,len(b),2):
        lo=b[i]-256*(b[i]>127); hi=b[i+1] if i+1<len(b) else 0; hi-=256*(hi>127); o.append((lo+(hi<<8))&65535)
    return o
ADR=lambda n:'127.0.%d.%d'%(1+n//200,1+n%200)
def sock(p,h='127.0.0.1'): s=socket.socket(socket.AF_INET,socket.SOCK_DGRAM); s.setsockopt(socket.SOL_SOCKET,socket.SO_RCVBUF,1<<20); s.bind((h,p)); s.setblocking(False); return s
def pack(ms,me=0): w=[x for d,i,v in ms for x in [d,i,len(v)]+v]+[me]; return struct.pack('>%dH'%len(w),*w)
def split(b):
    w=struct.unpack('>%dH'%(len(b)//2),b[:len(b)//2*2]); i=0
    while i+3<len(w): n=w[i+2]; yield w[i],w[i+1],w[i+3:i+3+n]; i+=3+n
first={}; ev={}
M=sock(4640); SV={sock(4534,ADR(i)):i for i in range(N)}; q=[]; k=0; cl={}
def later(s,d,to):
    global k; k+=1; heapq.heappush(q,(now()+D,k,s,d,to))
class C: pass
while now()-t0<secs:
    for s in select.select([M]+list(SV),[],[],.0005)[0]:
        while 1:
            try: b,f=s.recvfrom(8192)
            except OSError: break
            for d,i,v in split(b):
                if s is not M:
                    if d==53:
                        n=SV[s]; note('ask',n); first.setdefault(n,now()-t0)
                        if n%11==10: continue # one in eleven never answers
                        later(s,pack([(51,0,I(4534)+T('')+T('Server %03d'%n)+I(n%5)+I(0)+I(18)+T('0.2.9')+I(16)+T('')+T('test')+T('')+T(''))]),f)
                    continue
                c=cl.get(f)
                if d in(11,6) and (c is None or c.gone):
                    c=cl[f]=C(); c.sent=0; c.pend={}; c.gone=False; c.go=False; c.id=20; c.salt=list(v[-8:]); c.quiet=now()
                    note('login')
                if c is None or c.gone: continue
                c.quiet=now()
                if d in(11,6): later(M,pack([(5,17,[1]+I(0)+I(18)+T('127.0.0.1:%d'%f[1])+c.salt)]),f)
                elif d==1: [c.pend.pop(x,None) for x in v]
                elif d==52 and not c.go: c.go=True; note('list asked')
                elif d==28: c.id+=1; note('sync'); later(M,pack([(27,c.id,[v[3]])]),f)
                elif d==21: c.id+=1; note('ids'); later(M,pack([(20,c.id,[c.id*50,v[0] if v else 50])]),f)
                elif d==7: c.gone=True; note('logout')
                if i and d not in(11,6): later(M,pack([(1,0,[i])]),f)
    t=now()
    for f,c in cl.items():
        if c.gone or not c.go: continue
        # the real master (nServerInfo::RunMaster) fills up to eleven on their way once fewer than three are left
        if len(c.pend)<3 and c.sent<N:
            ms=[]
            for _ in range(11-len(c.pend)):
                if c.sent<N: c.id+=1; m=(50,c.id,I(4534)+T(ADR(c.sent))+I(c.sent+1)); c.pend[c.id]=[t,m]; ms.append(m); c.sent+=1
            later(M,pack(ms),f)
            if c.sent==N: note('last listed')
        for p in c.pend.values():
            if t-p[0]>.5: p[0]=t; later(M,pack([p[1]]),f)
        if c.sent==N and not c.pend: c.gone=True; note('list taken'); later(M,pack([(3,0,T('Server list completely sent.'))]),f)
    while q and q[0][0]<=now(): _,_,s,b,f=heapq.heappop(q); s.sendto(b,f)
note('end')
t=ev.get('login',0); live=[v for n,v in first.items() if n%11!=10]
print('%.3f %.3f %.3f'%(ev.get('list taken',9999)-t,sorted(live)[len(live)//2]+D-t if len(live)>=N-N//11-1 else 9999,max(live,default=9999)+D-t if len(live)>=N-N//11-1 else 9999))
