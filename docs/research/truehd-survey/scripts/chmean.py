import sys
d=open(sys.argv[1],'rb').read()
i=d.find(b'\xf8\x72\x6f\xba')
m=d[i:i+40]
print('major sync hex', m[:32].hex())
bits=''.join(f'{b:08b}' for b in m[18:32])
p=0
def r(n):
    global p; v=int(bits[p:p+n],2); p+=n; return v
f=[('reserved',6),('2ch_ctl',1),('6ch_ctl',1),('8ch_ctl',1),('rsv',1),('drc_start_up_gain',7),('2ch_dialnorm',6),('2ch_mix',6),('6ch_dialnorm',5),('6ch_mix',6),('6ch_src',5),('8ch_dialnorm',5),('8ch_mix',6),('8ch_src',6),('rsv',1),('extra_cm_present',1)]
out={}
for n,w in f: out[n]=r(w)
print(out)
if out['extra_cm_present']:
    L=r(4); print('extra_cm_length',L)
    o={}
    o['16ch_dialnorm']=r(5);o['16ch_mix']=r(6);o['16ch_count']=r(5)+1;o['dyn_object_only']=r(1)
    if o['dyn_object_only']: o['lfe_present']=r(1)
    else:
        cd=r(4);o['content_desc']=f'{cd:04b}'
        if cd&1:
            o['chan_distribute']=r(1);r(1);o['lfe_only']=r(1)
            if not o['lfe_only']: r(1);o['ch_assign']=f'{r(10):010b}'
        if cd&2:o['isf']=f'{r(3):03b}'
        if cd&4:o['dyn_objects']=r(5)+1
    print(o)
