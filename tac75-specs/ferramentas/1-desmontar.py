import sys,struct
from capstone import *
b=open(sys.argv[1],'rb').read();B=0x08000000
md=Cs(CS_ARCH_ARM,CS_MODE_THUMB|CS_MODE_MCLASS);md.skipdata=True
ins=[];
for i in md.disasm(b[0x53d0:0x20a40],B+0x53d0): ins.append((i.address,i.size,i.mnemonic,i.op_str))
import pickle;pickle.dump(ins,open('ins.pkl','wb'))
print(len(ins))
# literais de perifericos
per={0x40020000:'GPIOA',0x40020400:'GPIOB',0x40020800:'GPIOC',0x40020C00:'GPIOD',0x40003800:'SPI2',0x40013000:'SPI1',0x40003C00:'SPI3',0x40012000:'ADC1',0x40026000:'DMA1',0x40026400:'DMA2',0x40010000:'TMR1',0x40040000:'OTGHS',0x50000000:'OTGFS',0x40023C00:'FLASH'}
from collections import defaultdict
d=defaultdict(list)
for a,s,m,o in ins:
    if m.startswith('ldr') and '[pc' in o:
        try: off=int(o.split('#')[1].rstrip(']'),16)
        except: continue
        p=((a+4)&~3)+off-B
        if p+4<=len(b):
            v=struct.unpack_from('<I',b,p)[0]
            for k,n in per.items():
                if k<=v<k+0x400: d[n].append((hex(a),hex(v)))
for n in d: print(n,len(d[n]),d[n][:14])
# comparacoes com subcomandos 0xfb/0xfc/0xfe/0xff
for idx,(a,s,m,o) in enumerate(ins):
    if m.startswith('cmp') and any(o.endswith(x) for x in ('#0xfb','#0xfc','#0xfe','#0xe5')): print('cmp',hex(a),o)
