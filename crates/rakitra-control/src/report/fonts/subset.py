# SPDX-License-Identifier: AGPL-3.0-only
# Makes the small fonts next to this file, from the variable fonts of https://github.com/google/fonts
# (ofl/notosans/NotoSans.ttf and ofl/notosanssc/NotoSansSC.ttf). Run it again after changing
# ../words/zh.json: python3 subset.py FOLDER_WITH_BOTH_FONTS ..    Needs: pip install fonttools
import sys,json
from fontTools.ttLib import TTFont
from fontTools.varLib.instancer import instantiateVariableFont
from fontTools import subset
src,out=sys.argv[1:3]
r=lambda a,b:set(range(a,b+1))
common=r(0x20,0x7e)|r(0xa0,0xff)|set(map(ord,'–—‘’“”„•…€₹№'))
zh=set(map(ord,open(out+'/words/zh.json').read()+open(out+'/countries.zh.txt').read()))
level1=set()
for hi in range(0xb0,0xd8):
    for lo in range(0xa1,0xff):
        try: level1.add(ord(bytes([hi,lo]).decode('gb2312')))
        except UnicodeDecodeError: pass
cjk=r(0x3000,0x3011)|r(0xff01,0xff5e)
jobs=[('NotoSans',{'wdth':100},'NotoSans',common|r(0x100,0x17f)|r(0x400,0x45f)|r(0x490,0x491)|r(0x900,0x97f)|{0x200c,0x200d,0x25cc},None),
      ('NotoSansSC',{},'NotoSansSC',None,None)]
for name,ax,o,chars,_ in jobs:
    for weight,label in((400,'Regular'),(700,'Bold')):
        f=instantiateVariableFont(TTFont(f'{src}/{name}.ttf'),{**ax,'wght':weight},updateFontNames=False)
        use=chars or (common|cjk|zh|(level1 if weight==400 else set()))
        opt=subset.Options(); opt.hinting=False; opt.layout_features=['*'] if name=='NotoSans' else []
        opt.name_IDs=[0,1,2,3,4,5,6,13,14]; opt.notdef_outline=True
        if name!='NotoSans': opt.drop_tables+=['GSUB','GPOS','vhea','vmtx','GDEF','BASE']
        s=subset.Subsetter(opt); s.populate(unicodes=use); s.subset(f)
        p=f'{out}/fonts/{o}-{label}.ttf'; f.save(p); print(p,len(f.getBestCmap()))
