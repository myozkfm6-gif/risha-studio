#!/usr/bin/env python3
"""
أمثلة إطار-بإطار من أصول Kenney (CC0 1.0): خلفية + لاعب يمشي (11 إطاراً) + سلايم + ذبابة.
الإطارات تُجمع في شريط صورة واحد وتُبدَّل بقناة frame (تبديل منطقة) — نفس آلية ريشة لتبديل الرسوم.
الاستخدام: import_kenney.py <مجلد Platformer assets> <مجلد الإخراج>
"""
import io, os, sys
from PIL import Image
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from import_godot_cutout import pack

W, H, FPS = 1280, 720, 24


def strip(paths):
    ims = [Image.open(p).convert('RGBA') for p in paths]
    w = sum(i.width for i in ims) + 2 * len(ims)
    h = max(i.height for i in ims)
    out = Image.new('RGBA', (w, h), (0, 0, 0, 0))
    regs, x = [], 0
    for i in ims:
        out.paste(i, (x, h - i.height))
        regs.append([x, h - i.height, i.width, i.height])
        x += i.width + 2
    b = io.BytesIO(); out.save(b, 'PNG', optimize=True)
    return b.getvalue(), out.size, regs


def build(root, out, name, title, player, bg_file, frames=144):
    base = os.path.join(root, 'Base pack (360 assets)')
    nid = [1]
    def alloc():
        i = nid[0]; nid[0] += 1; return i
    assets, blobs, layers, bones, tracks = [], {}, [], [], []

    def asset(nm, data, size):
        aid = alloc(); assets.append(dict(id=aid, name=nm, mime='image/png', width=size[0], height=size[1])); blobs[aid] = data; return aid

    def key(f, v, kind='linear'):
        return dict(frame=float(f), value=float(v), interp={"kind": kind})

    # الخلفية: صورة تملأ المشهد
    bgim = Image.open(bg_file).convert('RGBA')
    bb = io.BytesIO(); bgim.save(bb, 'PNG', optimize=True)
    bg = asset(os.path.basename(bg_file), bb.getvalue(), bgim.size)
    k = max(W / bgim.width, H / bgim.height)
    layers.append(dict(id=alloc(), name='الخلفية', kind='image', visible=True, locked=True, opacity=1.0, blend='normal', bone=None, cells=[],
                       image=dict(asset=bg, regions=[[0, 0, bgim.width, bgim.height]], region=0, x=W / 2, y=H / 2 - (bgim.height * k - H) / 2, rot=0.0, sx=k, sy=k)))

    def walker(lname, paths, y, x0, x1, scale, every, flip=False, bob=0.0, start=0, end=None):
        end = end or frames - 1
        data, size, regs = strip(paths)
        aid = asset(lname + '.png', data, size)
        bid = alloc()
        bones.append(dict(id=bid, name=lname, parent=None, x=x0, y=y, rot=0.0, sx=-scale if flip else scale, sy=scale, length=40.0, color=0xFFFF8A1E, limit=None))
        lid = alloc()
        layers.append(dict(id=lid, name=lname, kind='image', visible=True, locked=False, opacity=1.0, blend='normal', bone=bid, cells=[],
                           image=dict(asset=aid, regions=regs, region=0, x=0.0, y=-max(r[3] for r in regs) / 2, rot=0.0, sx=1.0, sy=1.0)))
        tracks.append(dict(target={"type": "bone", "id": bid}, channel='x', keys=[key(start, x0), key(end, x1)]))
        fk, f, i = [], start, 0
        while f <= end:
            fk.append(key(f, i % len(regs), 'step')); f += every; i += 1
        tracks.append(dict(target={"type": "layer", "id": lid}, channel='frame', keys=fk))
        if bob:
            bk, f, up = [], start, True
            while f <= end:
                bk.append(key(f, y - (bob if up else 0), 'ease')); f += 12; up = not up
            tracks.append(dict(target={"type": "bone", "id": bid}, channel='y', keys=bk))

    pw = sorted(os.path.join(base, 'Player', f'{player}_walk', 'PNG', f) for f in os.listdir(os.path.join(base, 'Player', f'{player}_walk', 'PNG')))
    ground = H * 0.83
    walker('اللاعب', pw, ground, -80, W + 80, 1.6, 2)
    walker('سلايم', [os.path.join(base, 'Enemies', f) for f in ('slimeWalk1.png', 'slimeWalk2.png')], ground, W + 60, W * 0.25, 1.5, 6)
    walker('ذبابة', [os.path.join(base, 'Enemies', f) for f in ('flyFly1.png', 'flyFly2.png')], H * 0.35, W * 0.9, W * 0.1, 1.3, 3, bob=26)
    doc = dict(schema=1, name=title, width=W, height=H, fps=FPS, frames=frames, background=0xFFD0F4F7, next_id=nid[0],
               layers=layers, bones=bones, tracks=tracks, assets=assets, ik_chains=[],
               meta={"source": "Kenney Platformer assets (kenney.nl)", "license": "CC0 1.0", "imported_by": "tools/import_kenney.py"})
    return pack(doc, blobs, os.path.join(out, name + '.risha'))


if __name__ == '__main__':
    root, out = sys.argv[1], sys.argv[2]
    os.makedirs(out, exist_ok=True)
    mush = os.path.join(root, 'Mushroom pack (50 assets)', 'Backgrounds')
    for name, title, p, bgf in [('kenney_grass', 'مغامرة في المروج', 'p1', 'bg_grasslands.png'),
                                ('kenney_desert', 'رحلة الصحراء', 'p2', 'bg_desert.png'),
                                ('kenney_shroom', 'غابة الفطر', 'p3', 'bg_shroom.png')]:
        f = build(root, out, name, title, p, os.path.join(mush, bgf))
        print(f, os.path.getsize(f))
