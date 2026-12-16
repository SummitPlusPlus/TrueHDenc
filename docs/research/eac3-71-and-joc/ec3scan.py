import sys, collections
data=open(sys.argv[1],'rb').read()
class BR:
    def __init__(s,b,pos=0): s.b=b; s.p=pos
    def u(s,n):
        v=0
        for _ in range(n):
            v=(v<<1)|((s.b[s.p>>3]>>(7-(s.p&7)))&1); s.p+=1
        return v
    def vb(s,n):
        v=0
        while True:
            v+=s.u(n)
            if not s.u(1): break
            v=(v+1)<<n
        return v
i=0; frames=[]; 
while i+6<len(data):
    assert data[i]==0x0b and data[i+1]==0x77, i
    r=BR(data,(i+2)*8)
    strmtyp=r.u(2); subid=r.u(3); frmsiz=r.u(11); size=(frmsiz+1)*2
    fscod=r.u(2); nb=r.u(2); acmod=r.u(3); lfe=r.u(1); bsid=r.u(5)
    frames.append((i,size,strmtyp,subid,acmod,lfe,bsid,nb))
    i+=size
c=collections.Counter((f[2],f[3],f[4],f[5],f[6],f[1]) for f in frames)
print("frames",len(frames)); 
for k,v in sorted(c.items()): print(" strmtyp,subid,acmod,lfe,bsid,size",k,v)
# EMDF scan: bit-search 0x5838 in each frame
PIDS=collections.Counter(); prot=collections.Counter(); keyids=collections.Counter(); found=0; lens=collections.Counter()
for (off,size,*_) in frames:
    fb=data[off:off+size]; nbits=size*8
    hits=[]
    for p in range(16,nbits-32):
        if ((fb[p>>3]<<16|fb[(p>>3)+1]<<8|fb[(p>>3)+2])>>(8-(p&7)))&0xffff==0x5838: hits.append(p)
    for p in hits:
        r=BR(fb,p+16)
        try:
            clen=r.u(16); start=r.p
            ver=r.u(2)
            if ver==3: ver+=r.vb(2)
            kid=r.u(3)
            if kid==7: kid+=r.vb(3)
            pl=[]
            while True:
                pid=r.u(5)
                if pid==0x1f: pid+=r.vb(5)
                if pid==0: break
                # payload config
                smploffste=r.u(1)
                if smploffste: r.u(11); r.u(1)
                if r.u(1): r.vb(11)   # duratione
                if r.u(1): r.vb(2)    # groupide
                if r.u(1): r.u(8)     # codecdatae
                discard=r.u(1)
                if not discard:
                    pfa=0
                    if not smploffste:
                        pfa=r.u(1)
                        if pfa: r.u(2)
                    if smploffste or pfa: r.u(5); r.u(2)
                psize=r.vb(8)
                r.p+=psize*8
                pl.append((pid,psize))
            pp=r.u(2); ps=r.u(2)
            if r.p-start>clen*8+8 or ver>3: continue
            found+=1; keyids[(ver,kid)]+=1; prot[(pp,ps)]+=1; lens[clen]+=1
            for pid,ps_ in pl: PIDS[(pid,ps_)]+=1
        except IndexError: pass
print("EMDF containers",found,"version,key_id",dict(keyids),"protection len primary/secondary codes",dict(prot))
print("payload id,size:",dict(PIDS.most_common(12)))
print("container lengths",dict(lens.most_common(5)))
tot=collections.Counter()
for (pid,ps_),v in PIDS.items(): tot[pid]+=v
print("per payload id total containers:",dict(tot))
