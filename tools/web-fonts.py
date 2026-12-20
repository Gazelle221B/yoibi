"""Build a small, self-hosted subset for the harbour dialog."""
from pathlib import Path
from fontTools.ttLib import TTFont
from fontTools.varLib.instancer import instantiateVariableFont
from fontTools import subset
import sys
fonts=Path(sys.argv[1])
root=Path(__file__).resolve().parents[1]
text="".join(p.read_text(encoding='utf-8') for path in [root/'web',root/'lab'] for p in path.rglob('*')
    if p.is_file() and (p.name=='exhibit.json' or p.suffix in ['.html','.js','.css']) and 'pkg' not in p.parts)
for source,dest,weight in [('Cinzel','cinzel',590),('NotoSerifJP','ship',560)]:
    font=TTFont(fonts/(source+'.ttf'))
    options=subset.Options()
    options.layout_features=['kern','liga','ccmp','locl','mark']
    options.name_IDs=['*']
    sub=subset.Subsetter(options=options)
    chars=set(range(32,127))
    if dest=='ship':
        chars.update(map(ord,text))
        chars.update(range(0x3041,0x30ff))
    sub.populate(unicodes=chars)
    sub.subset(font)
    font=instantiateVariableFont(font,{'wght':weight},inplace=True)
    for record in font['name'].names:
        if record.nameID in (1,3,4,6,16,17):
            label='Yoibi '+dest.title()
            if record.nameID==6:label=label.replace(' ','')
            if record.nameID==17:label='Regular'
            record.string=label.encode(record.getEncoding(),errors='ignore')
    font.flavor='woff2'
    path=root/'assets'/(dest+'.woff2')
    font.save(path)
    print(dest,path.stat().st_size)
