import sys, collections
def go(path):
    d=open(path,'rb').read(); p=0; n=0; nss=None
    flags=collections.Counter(); ms_int=[]; last_ms=None; bad_nonrestart=0
    while p+4<=len(d):
        ln=((d[p]<<8|d[p+1])&0xfff)*2
        if ln==0: break
        q=p+4; ms=False
        if d[q:q+4]==b'\xf8\x72\x6f\xba':
            ms=True; m=d[q:]; nss=m[16]>>4
            hdr=28 if not (m[29-1]&1) else 28  # length checked below
            # extra_channel_meaning_present: last bit before CRC at byte 25 bit0
            ecm=m[25]&1
            hl=28
            if ecm: hl=28+ ((m[26]>>4)+1)*2 if False else 32
            q+=hl
            if last_ms is not None: ms_int.append(n-last_ms)
            last_ms=n
        for s in range(nss):
            w=d[q]<<8|d[q+1]; ex=w>>15&1; nr=w>>14&1; ck=w>>13&1; rs=w>>12&1
            flags[(s,'extraword',ex)]+=1; flags[(s,'checkdata',ck)]+=1; flags[(s,'reserved',rs)]+=1
            if nr==ms: bad_nonrestart+=1
            q+=2+2*ex
        p+=ln; n+=1
    c=collections.Counter(ms_int)
    print(path.split('/')[-1], 'AUs',n,'major sync intervals',sorted(c.items())[:6],'bad nonrestart',bad_nonrestart)
    for k in sorted(flags): print('   ',k,flags[k])
for f in sys.argv[1:]: go(f)
