#!/usr/bin/env python3
"""يولّد كتالوج المشاريع الجاهزة: كل شخصية × كل خلفية × حركاتها، مرقّمة، مع صورة مصغّرة لكل مشروع مرسومة بمحرك ريشة.
الاستخدام: make_catalog.py RISHA_BIN EXAMPLES_DIR MEASURE.json OUT_DIR [--only N]"""
import json, os, subprocess, sys, tempfile
from PIL import Image
BIN, EX, MEAS, OUT = sys.argv[1:5]
only = int(sys.argv[sys.argv.index('--only') + 1]) if '--only' in sys.argv else None
here = os.path.dirname(os.path.abspath(__file__))
src = json.load(open(os.path.join(here, 'catalog_sources.json')))
meas = json.load(open(MEAS))
os.makedirs(os.path.join(OUT, 'thumbs'), exist_ok=True)
T = tempfile.mkdtemp()
items = []
n = 0
bgs = list(src['backgrounds'].items())
def combos():
    # كل حركة لكل شخصية على مكان مختلف (بالتناوب) حتى ما يتكرر نفس المشهد
    for ci, (ck, c) in enumerate(src['characters'].items()):
        per = c.get('per', 1 if c.get('rotate') else 4)
        for ai, a in enumerate(c['anims']):
            for j in range(per):
                yield ck, c, bgs[(ci * 7 + ai * 5 + j * 11) % len(bgs)], a
for ck, c, (bk, b), a in combos():
        if True:
            anim, vm, vf, across, dirn = a
            n += 1
            verb = vf if c['g'] == 'f' and vf else (vm or vf)
            title = f"{c['name']} {verb} {b['name']}"
            m = meas[ck]
            scale = b['human_h'] * c['size'] / m['height']
            info = json.loads(subprocess.check_output([BIN, 'info', os.path.join(EX, b['file'])]))
            secs = 8 if across else 6
            recipe = dict(title=title, bg_keep=b['keep'], bg_drop=b.get('drop', []), bg_front=b['front'], ch_drop=c['drop'], anim=anim,
                          secs=secs, anchor=m['anchor'], place=[info['width'] * 0.5, b['ground']], scale=round(scale, 4), dir=dirn, across=across)
            items.append(dict(n=n, title=title, ch=c['file'], bg=b['file'], recipe=recipe, credit=f"{c['name']} + خلفية {b['name']}"))
            if only and n != only:
                continue
            out = os.path.join(T, 'p.risha'); png = os.path.join(T, 'p.png')
            subprocess.check_call([BIN, 'compose', os.path.join(EX, b['file']), os.path.join(EX, c['file']), out, json.dumps(recipe, ensure_ascii=False)], stdout=subprocess.DEVNULL)
            subprocess.check_call([BIN, 'png', out, png, '--frame', str(int(secs * info['fps'] * 0.4)), '--scale', f"{260 / info['width']:.4f}"], stdout=subprocess.DEVNULL)
            Image.open(png).convert('RGB').save(os.path.join(OUT, 'thumbs', f'{n}.jpg'), quality=72, optimize=True)
            print(n, title, flush=True)
json.dump(items, open(os.path.join(OUT, 'catalog.json'), 'w'), ensure_ascii=False, indent=0)
print('total', len(items))
