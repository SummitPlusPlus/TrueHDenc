import sys
def frames(b):
    i=0
    while i<len(b):
        assert b[i:i+2]==b'\x0b\x77'
        n=(((b[i+2]&7)<<8)|b[i+3])+1; yield b[i:i+2*n]; i+=2*n
a=list(frames(open(sys.argv[1],'rb').read())); d=list(frames(open(sys.argv[2],'rb').read()))
print(len(a),len(d))
with open(sys.argv[3],'wb') as o:
    for x,y in zip(a,d): o.write(x); o.write(y)
