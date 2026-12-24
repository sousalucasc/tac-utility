import struct,pickle
b=open('D:/tac75-software/tac75-specs/firmware-oficial/2782_v502.bin','rb').read()
o=0x1752c
for t in range(0,9):
    p=o+t*0x1000
    if p+0x1000>len(b): print(t,'fora do arquivo');break
    c=struct.unpack_from('<2048H',b,p); mono=all(c[i]<=c[i+1] for i in range(2046))
    print(t,'max(+0xffc)=%d = %.3f mm'%(c[2046],c[2046]/200),'ult=%d'%c[2047],'monotona',mono,'amostras',[c[i] for i in range(0,2047,256)])
ins=pickle.load(open('ins.pkl','rb'))
print([(hex(a),m,op) for a,s,m,op in ins if op.endswith('#0x25d]')][:20])
print([(hex(a),m,op) for a,s,m,op in ins if '0x425d' in op or '0x41df' in op or op.endswith('#0x1df]')][:20])
print([(hex(a),m,op) for a,s,m,op in ins if op.endswith('#0xb48]') and m.startswith('str')])
