import sys, math, collections
def analyse(path):
    d=open(path,'rb').read(); p=0; aus=[]
    peak=None; sr=None
    while p+4<=len(d):
        w=(d[p]<<8|d[p+1]); ln=(w&0xfff)*2; it=d[p+2]<<8|d[p+3]
        ms=None
        if d[p+4:p+8]==b'\xf8\x72\x6f\xba':
            m=d[p+4:]
            pk=((m[14]<<8)|m[15]); vbr=pk>>15; pk&=0x7fff
            fmt=m[4]; srcode=fmt>>4; sr=(48000 if srcode&8==0 else 44100)<<(srcode&7)
            ms=(vbr,pk,m[10]<<8|m[11])
            peak=pk
        aus.append((ln,it,ms)); p+=ln
        if ln==0: break
    n=len(aus)
    # unwrap input timing
    its=[]; base=0; prev=None
    for ln,it,_ in aus:
        if prev is not None and it<prev-30000: base+=65536
        its.append(it+base); prev=it
    gaps=[its[i+1]-its[i] for i in range(n-1)]
    c=collections.Counter(gaps)
    # rule: gap_after_unit >= ceil(bytes*128/peak)
    viol=sum(1 for i in range(n-1) if gaps[i] < math.ceil(aus[i][0]*128/peak))
    # lead: output time = 40*i ; input time = its[i]-its[0]
    lead=[ (its[i]-its[0]) - 40*i for i in range(n)]
    peaks=set(a[2][1] for a in aus if a[2]); vbrs=set(a[2][0] for a in aus if a[2]); flags=set(hex(a[2][2]) for a in aus if a[2])
    sizes=[a[0] for a in aus]
    print(f"{path.split('/')[-1]}: AUs {n}, sr {sr}, peak codes {sorted(peaks)} -> {[round(x*sr/16/1e6,3) for x in peaks]} Mbit/s, is_vbr {vbrs}, flags {flags}")
    print(f"  AU bytes min/avg/max {min(sizes)}/{sum(sizes)/n:.0f}/{max(sizes)}; max AU rate {max(sizes)*8*sr/40/1e6:.2f} Mbit/s")
    print(f"  input_timing gaps: distinct {len(c)}; min {min(gaps)} max {max(gaps)} mean {sum(gaps)/len(gaps):.3f}; top {c.most_common(5)}")
    print(f"  gaps shorter than ceil(bytes*128/peak): {viol}")
    print(f"  input-vs-output lead (samples): min {min(lead)} max {max(lead)}; first its {its[0]}")
    # min peak code that would make constant-40 schedule legal
    print(f"  peak code needed for steady 40 gaps: {math.ceil(max(sizes)*128/40)} ({math.ceil(max(sizes)*128/40)*sr/16/1e6:.3f} Mbit/s)")
for f in sys.argv[1:]: analyse(f)
