import sys, collections
def go(path):
    d=open(path,'rb').read(); p=0; n=0; res=[]; nss=None
    while p+4<=len(d):
        ln=((d[p]<<8|d[p+1])&0xfff)*2
        if ln==0: break
        it=d[p+2]<<8|d[p+3]; q=p+4
        if d[q:q+4]==b'\xf8\x72\x6f\xba':
            m=d[q:]; nss=m[16]>>4; ecm=m[25]&1
            hl=28
            if ecm: hl=28+((m[26]>>4)+1)*2
            q+=hl
            ext=[]; 
            for s in range(nss):
                w=d[q]<<8|d[q+1]; ext.append(w>>15&1); q+=2+2*(w>>15&1)
            start=q
            # substream 0 begins at start
            sync=d[start]<<8|d[start+1]; ot=d[start+2]<<8|d[start+3]
            res.append((n,it,sync,ot))
        p+=ln; n+=1
    diffs=collections.Counter(((ot-it)&0xffff) for _,it,_,ot in res)
    # output timing should equal sample number = n*40 + const
    oc=collections.Counter(((ot - n*40)&0xffff) for n,_,_,ot in res)
    print(path.split('/')[-1], 'syncs', collections.Counter(hex(s) for _,_,s,_ in res), )
    print('   output_timing - input_timing (mod 65536):', sorted(diffs.items())[:8], '... distinct', len(diffs))
    print('   output_timing - 40*AU index:', oc.most_common(3))
    print('   first:', res[:2])
for f in sys.argv[1:]: go(f)
