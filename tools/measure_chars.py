#!/usr/bin/env python3
"""يقيس كل شخصية (نقطة الوقوف وطولها) وكل خلفية (خط الأرض والطول المناسب) بالرسم الحقيقي بمحرك ريشة.
الاستخدام: measure_chars.py RISHA_BIN EXAMPLES_DIR OUT.json"""
import json, os, subprocess, sys, tempfile
from PIL import Image
BIN, EX, OUT = sys.argv[1:4]
T = tempfile.mkdtemp()
blank = os.path.join(T, 'blank.risha')
subprocess.check_call([BIN, 'new', blank, 'فارغ', '3000', '2400', '24', '24'], stdout=subprocess.DEVNULL)

def bbox_of(char, drop, keep=None, frame=0):
    out = os.path.join(T, 'c.risha')
    r = dict(title='m', ch_drop=drop, anim='', secs=1, anchor=[0, 0], place=[0, 0], scale=1, dir=1)
    subprocess.check_call([BIN, 'compose', blank, os.path.join(EX, char), out, json.dumps(r)], stdout=subprocess.DEVNULL)
    png = os.path.join(T, 'c.png')
    subprocess.check_call([BIN, 'png', out, png, '--frame', str(frame), '--scale', '0.5'], stdout=subprocess.DEVNULL)
    im = Image.open(png).convert('RGBA')
    bg = im.getpixel((im.width - 1, im.height - 1))
    diff = Image.new('L', im.size)
    px = im.load(); dp = diff.load()
    for y in range(0, im.height):
        for x in range(0, im.width):
            p = px[x, y]
            if abs(p[0] - bg[0]) + abs(p[1] - bg[1]) + abs(p[2] - bg[2]) > 24:
                dp[x, y] = 255
    b = diff.getbbox()
    return [v * 2 for v in b]

CH = json.load(open(os.path.join(os.path.dirname(os.path.abspath(__file__)), 'catalog_sources.json')))
res = {}
for k, c in CH['characters'].items():
    b = bbox_of(c['file'], c.get('drop', []))
    res[k] = dict(anchor=[(b[0] + b[2]) / 2, b[3]], height=b[3] - b[1], width=b[2] - b[0])
    print(k, res[k], flush=True)
json.dump(res, open(OUT, 'w'), ensure_ascii=False, indent=1)
