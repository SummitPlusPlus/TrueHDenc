import sys, numpy as np
ch=int(sys.argv[3]); d=int(sys.argv[4]) if len(sys.argv)>4 else 256
a=np.fromfile(sys.argv[1],dtype='<f4').reshape(-1,ch); b=np.fromfile(sys.argv[2],dtype='<f4').reshape(-1,ch)
b=b[d:]; n=min(len(a),len(b)); a=a[:n]; b=b[:n]
names=sys.argv[5].split(',') if len(sys.argv)>5 else [str(i) for i in range(ch)]
for c in range(ch):
    e=a[:,c]-b[:,c]; s=10*np.log10(np.sum(a[:,c]**2)/max(np.sum(e**2),1e-20))
    w=[]
    for k in range(0,n-48000,48000):
        p=np.sum(a[k:k+48000,c]**2); q=np.sum(e[k:k+48000]**2)
        if p>1e-6: w.append(10*np.log10(p/max(q,1e-20)))
    corr=[np.dot(a[:,c],b[:,j]) for j in range(ch)]
    print(f"{names[c]:4} SNR {s:5.1f} dB  worst1s {min(w) if w else float('nan'):5.1f}  best-match ch {names[int(np.argmax(corr))]}")
