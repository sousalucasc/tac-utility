import pickle,sys,struct
ins=pickle.load(open('ins.pkl','rb'));b=open('D:/tac75-software/tac75-specs/firmware-oficial/2782_v502.bin','rb').read()
for r in sys.argv[1:]:
    lo,hi=[int(x,16) for x in r.split('-')];print('=====',r)
    for a,s,m,o in ins:
        if lo<=a<hi:
            e=''
            if m.startswith('ldr') and '[pc' in o and '#' in o:
                p=((a+4)&~3)+int(o.split('#')[1].rstrip(']'),16)-0x08000000
                if p+4<=len(b): e=' ; =0x%x'%struct.unpack_from('<I',b,p)[0]
            print('%x %s %s%s'%(a,m,o,e))
