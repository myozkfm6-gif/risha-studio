#!/usr/bin/env python3
"""
يحوّل شخصيات شخبط المتجهية المربوطة بالعظام، وأماكنه المرسومة، إلى مشاريع ريشة ‎.risha‎.
الرسم يبقى خطوطاً وتعبئات متجهية حقيقية (مو صور مقطعة)، كل نقطة مربوطة بالعظام بأوزانها الأصلية،
وكل حركة تتحول إلى مفاتيح على العظام بالخط الزمني، فتبقى قابلة للتعديل داخل ريشة.

المدخل: ملفات JSON تطلعها tools/shakhbat_dump/DumpForRisha.kt و DumpSetsForRisha.kt.
الاستخدام:
  import_shakhbat.py char  CHAR.json OUT.risha            -> يطبع قياس الشخصية JSON
  import_shakhbat.py set   SET.json  SKY OUT.risha TITLE  (SKY: day|dawn|sunset|night)
"""
import json, math, os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from import_godot_cutout import pack
from import_openbone import trs, mul, app, inv, simplify

K = 1.6            # وحدة شخبط -> بكسل ريشة
OX, OY = 640.0, 640.0
W, H = 1280, 720


def argb(v):
    if v is None:
        return None
    return int(v) & 0xFFFFFFFF


def flatten(cmds, n=8):
    """يقسم المسار إلى مسارات فرعية، كل نقطة معها رقمها الأصلي (أو مزيج لنقاط المنحنى)."""
    subs, cur, closed = [], None, False
    idx = 0  # رقم نقطة التحكم بترتيب الأوزان
    last = None  # (pos, idx)
    for c in cmds:
        k = c[0]
        if k == 'M':
            if cur and len(cur) > 1:
                subs.append((cur, closed))
            cur, closed = [((c[1], c[2]), [(idx, 1.0)])], False
            last = ((c[1], c[2]), idx); idx += 1
        elif k == 'L':
            cur.append(((c[1], c[2]), [(idx, 1.0)]))
            last = ((c[1], c[2]), idx); idx += 1
        elif k == 'C':
            p0, i0 = last
            p1, p2, p3 = (c[1], c[2]), (c[3], c[4]), (c[5], c[6])
            i1, i2, i3 = idx, idx + 1, idx + 2
            for s in range(1, n + 1):
                t = s / n; u = 1 - t
                b = (u * u * u, 3 * u * u * t, 3 * u * t * t, t * t * t)
                x = b[0] * p0[0] + b[1] * p1[0] + b[2] * p2[0] + b[3] * p3[0]
                y = b[0] * p0[1] + b[1] * p1[1] + b[2] * p2[1] + b[3] * p3[1]
                cur.append(((x, y), [(i0, b[0]), (i1, b[1]), (i2, b[2]), (i3, b[3])]))
            last = (p3, i3); idx += 3
        elif k == 'Z':
            closed = True
    if cur and len(cur) > 1:
        subs.append((cur, closed))
    return subs


def to_scene_mat(m):
    a, b, c, d, tx, ty = m
    return (a, -b, -c, d, OX + K * tx, OY - K * ty)


def decompose(m):
    a, b, c, d, tx, ty = m
    sx = math.hypot(a, b) or 1e-6
    r = math.atan2(b, a)
    sy = (a * d - b * c) / sx
    return tx, ty, r, sx, sy


def convert_char(src, out):
    d = json.load(open(src, encoding='utf-8'))
    nid = [1]

    def alloc():
        i = nid[0]; nid[0] += 1; return i

    names = [b['name'] for b in d['bones']]
    bix = {n: i for i, n in enumerate(names)}
    bid = [alloc() for _ in names]
    setup = [to_scene_mat(m) for m in d['setup']]
    palette = [0xFF8E2D6F, 0xFFFF8A1E, 0xFF2E9BE6, 0xFF3DBE8B]
    bones = []
    for i, b in enumerate(d['bones']):
        p = bix.get(b['parent']) if b['parent'] else None
        loc = setup[i] if p is None else mul(inv(setup[p]), setup[i])
        x, y, r, sx, sy = decompose(loc)
        bones.append(dict(id=bid[i], name=b['label'] or b['name'], parent=bid[p] if p is not None else None, x=x, y=y, rot=r, sx=sx, sy=sy,
                          length=max(4.0, float(b.get('len') or 0) * K), color=palette[i % 4], limit=None))

    # ───── الطبقات: طبقة لكل (خانة، مرفق) بنفس ترتيب الرسم ─────
    layers, vis = [], {}
    minx = miny = 1e9; maxx = maxy = -1e9
    for si, s in enumerate(d['slots']):
        sb = bix[s['bone']]
        for a in s['atts']:
            cmds, wts = a['cmds'], a.get('weights')
            # موضع كل نقطة تحكم بالراحة (مشهد) وأوزانها
            pts_rest, pts_w = [], []
            npts = sum(1 if c[0] in 'ML' else 3 if c[0] == 'C' else 0 for c in cmds)
            if wts and len(wts) == npts:
                for v in wts:
                    sx_ = sy_ = 0.0; ww = {}
                    for (bi, lx, ly, w) in v:
                        px, py = app(d['setup'][bi], lx, ly)
                        sx_ += px * w; sy_ += py * w; ww[bi] = ww.get(bi, 0) + w
                    pts_rest.append((sx_, sy_)); pts_w.append(ww)
            else:
                for c in cmds:
                    for j in range(1, len(c), 2):
                        pts_rest.append(app(d['setup'][sb], c[j], c[j + 1])); pts_w.append({sb: 1.0})
            # نعيد بناء الأوامر بإحداثيات الراحة العالمية
            rc, k = [], 0
            for c in cmds:
                if c[0] in 'ML':
                    rc.append([c[0], *pts_rest[k]]); k += 1
                elif c[0] == 'C':
                    rc.append(['C', *pts_rest[k], *pts_rest[k + 1], *pts_rest[k + 2]]); k += 3
                else:
                    rc.append(c)
            fill = argb(a.get('fill')); stroke = argb(a.get('stroke'))
            width = float(a.get('width') or 0) * K if stroke is not None else 0.0
            strokes = []
            for sub, closed in flatten(rc):
                P, SK = [], []
                for (pos, mix) in sub:
                    x, y = OX + K * pos[0], OY - K * pos[1]
                    P.append(dict(x=round(x, 2), y=round(y, 2), p=1.0))
                    acc = {}
                    for (ci, cw) in mix:
                        for b_, w_ in pts_w[min(ci, len(pts_w) - 1)].items():
                            acc[b_] = acc.get(b_, 0) + w_ * cw
                    top = sorted(acc.items(), key=lambda t: -t[1])[:4]
                    tot = sum(w for _, w in top) or 1.0
                    top += [(None, 0.0)] * (4 - len(top))
                    SK.append({f'b{j}': (bid[b_] if b_ is not None else 0) for j, (b_, _) in enumerate(top)} | {f'w{j}': round(w / tot, 4) for j, (_, w) in enumerate(top)})
                    if s['name'] != 'shadow':
                        minx, maxx, miny, maxy = min(minx, x), max(maxx, x), min(miny, y), max(maxy, y)
                if fill is None and len(P) < 2:
                    continue
                strokes.append(dict(id=alloc(), color=stroke if stroke is not None else (fill or 0xFF000000), width=round(width, 2), brush='ink',
                                    opacity=1.0, points=P, fill=fill if (closed or fill is not None) and len(P) >= 3 else None, closed=closed, skin=SK))
            if not strokes:
                continue
            lid = alloc()
            layers.append(dict(id=lid, name=f"{s['name']}·{a['name']}", kind='draw', visible=(s['default'] == a['name']), locked=False,
                               opacity=1.0, blend='normal', bone=None, image=None, part=None, cells=[dict(frame=0, strokes=strokes)]))
            vis.setdefault(si, []).append((a['name'], lid))

    # ───── الحركات ─────
    tracks, meta, start = {}, {}, 0
    for an in d['anims']:
        fr = an['frames']; n = len(fr)
        meta[f"anim.{an['name']}"] = f"{start}-{start + n - 1}"
        for i in range(len(names)):
            p = bix.get(d['bones'][i]['parent']) if d['bones'][i]['parent'] else None
            vals = {'x': [], 'y': [], 'rot': [], 'sx': [], 'sy': []}
            for f in fr:
                w = to_scene_mat(f['w'][i])
                loc = w if p is None else mul(inv(to_scene_mat(f['w'][p])), w)
                x, y, r, sx, sy = decompose(loc)
                if p is None:
                    x = setup[i][4]  # المشي بالمكان: الجذر ما يتنقل أفقياً (التركيب يحركه عبر الشاشة)
                for kk, v in zip(('x', 'y', 'rot', 'sx', 'sy'), (x, y, r, sx, sy)):
                    vals[kk].append(v)
            r = vals['rot']
            for k in range(1, n):
                while r[k] - r[k - 1] > math.pi: r[k] -= 2 * math.pi
                while r[k] - r[k - 1] < -math.pi: r[k] += 2 * math.pi
            for c, v in vals.items():
                tol = 0.004 if c == 'rot' else 0.003 if c in ('sx', 'sy') else 0.3
                for k in simplify(v, tol):
                    tracks.setdefault(('bone', bid[i], c), []).append(dict(frame=float(start + k), value=round(v[k], 5), interp={"kind": "linear"}))
        for si, opts in vis.items():
            if len(opts) == 1 and all(f['a'][si] == opts[0][0] for f in fr) and d['slots'][si]['default'] == opts[0][0]:
                continue
            for (name, lid) in opts:
                v = [1.0 if f['a'][si] == name else 0.0 for f in fr]
                prev = None
                for k in range(n):
                    if v[k] != prev:
                        tracks.setdefault(('layer', lid, 'opacity'), []).append(dict(frame=float(start + k), value=v[k], interp={"kind": "step"}))
                        prev = v[k]
        start += n
    for l in layers:
        if ('layer', l['id'], 'opacity') in tracks:
            l['visible'] = True
    out_tracks = [dict(target={"type": t, "id": i}, channel=c, keys=sorted(k, key=lambda x: x['frame'])) for (t, i, c), k in tracks.items()]
    meta.update({"source": "Shakhbat Studio original characters", "license": "© صاحب المشروع (شخبط/ريشة)",
                 "imported_by": "tools/import_shakhbat.py", "about": d.get('about', '')})
    doc = dict(schema=1, name=d['name'], width=W, height=H, fps=int(d.get('fps', 24)), frames=max(1, start), background=0xFFFFFFFF,
               next_id=nid[0], layers=layers, bones=bones, tracks=out_tracks, assets=[], ik_chains=[], meta=meta)
    pack(doc, {}, out)
    return dict(anchor=[round((minx + maxx) / 2, 1), round(OY, 1)], height=round(OY - miny, 1), width=round(maxx - minx, 1))


SKIES = {
    "day": (0xFF6EC6F0, 0xFFD4F1FB, 0.0, 0.0),
    "dawn": (0xFF7E8CC9, 0xFFF9C88B, 0.18, 0.2),
    "sunset": (0xFF5B4B9A, 0xFFFF9E5E, 0.25, 0.35),
    "night": (0xFF0E1A3A, 0xFF2B3A6B, 0.5, 1.0),
}


def mixc(a, b, t):
    ch = lambda c, s: (c >> s) & 255
    return 0xFF000000 | sum(int(ch(a, s) + (ch(b, s) - ch(a, s)) * t) << s for s in (16, 8, 0))


def alpha(c, a):
    return (int(max(0, min(1, a)) * ((c >> 24) & 255)) << 24) | (c & 0xFFFFFF)


def circle(cx, cy, r, n=28):
    return [dict(x=round(cx + r * math.cos(2 * math.pi * i / n), 2), y=round(cy + r * math.sin(2 * math.pi * i / n), 2), p=1.0) for i in range(n)]


def convert_set(src, sky, out, title):
    d = json.load(open(src, encoding='utf-8'))
    top, bot, dark, night = SKIES[sky]
    nid = [1]

    def alloc():
        i = nid[0]; nid[0] += 1; return i

    def ink_strokes(inks, tint=None):
        res = []
        for ink in inks:
            fill = argb(ink['fill']); stroke = argb(ink['stroke'])
            if tint is not None and fill is not None:
                fill = alpha(fill, tint)
            for sub, closed in flatten(ink['cmds']):
                P = [dict(x=round(p[0][0], 2), y=round(p[0][1], 2), p=1.0) for p in sub]
                if len(P) < 2:
                    continue
                res.append(dict(id=alloc(), color=stroke if stroke is not None else (fill or 0xFF000000), width=round(float(ink['width']) if stroke is not None else 0.0, 2),
                                brush='ink', opacity=1.0, points=P, fill=fill if len(P) >= 3 and fill is not None else None, closed=closed or fill is not None, skin=None))
        return res

    def layer(name, strokes):
        return dict(id=alloc(), name=name, kind='draw', visible=True, locked=False, opacity=1.0, blend='normal', bone=None, image=None, part=None,
                    cells=[dict(frame=0, strokes=strokes)])

    layers = []
    # السماء: شرائط متدرجة + شمس/قمر + نجوم + غيوم
    sky_st = []
    bands = 24
    for i in range(bands):
        y0, y1 = H * i / bands - 1, H * (i + 1) / bands + 1
        c = mixc(top, bot, i / (bands - 1))
        sky_st.append(dict(id=alloc(), color=c, width=0.0, brush='ink', opacity=1.0, closed=True, skin=None, fill=c,
                           points=[dict(x=-10, y=y0, p=1.0), dict(x=W + 10, y=y0, p=1.0), dict(x=W + 10, y=y1, p=1.0), dict(x=-10, y=y1, p=1.0)]))
    import random
    rng = random.Random(hash((d['id'], d['seed'], sky)) & 0xFFFF)
    if night > 0.5:
        for _ in range(70):
            x, y = rng.uniform(0, W), rng.uniform(0, H * 0.5)
            sky_st.append(dict(id=alloc(), color=0, width=0.0, brush='ink', opacity=1.0, closed=True, skin=None, fill=alpha(0xFFFFF6D0, rng.uniform(0.5, 1)), points=circle(x, y, rng.uniform(1, 2.4), 8)))
        sky_st.append(dict(id=alloc(), color=0, width=0.0, brush='ink', opacity=1.0, closed=True, skin=None, fill=0xFFF6F1D8, points=circle(1040, 120, 42)))
        sky_st.append(dict(id=alloc(), color=0, width=0.0, brush='ink', opacity=1.0, closed=True, skin=None, fill=top, points=circle(1060, 108, 38)))
    else:
        sun = {"day": (1060, 110, 0xFFFFE27A), "dawn": (220, 300, 0xFFFFC27A), "sunset": (980, 330, 0xFFFF8A4A)}[sky]
        sky_st.append(dict(id=alloc(), color=0, width=0.0, brush='ink', opacity=1.0, closed=True, skin=None, fill=alpha(sun[2], 0.35), points=circle(sun[0], sun[1], 70)))
        sky_st.append(dict(id=alloc(), color=0, width=0.0, brush='ink', opacity=1.0, closed=True, skin=None, fill=sun[2], points=circle(sun[0], sun[1], 46)))
        for _ in range(4):
            cx, cy, s = rng.uniform(80, W - 80), rng.uniform(60, 220), rng.uniform(0.7, 1.3)
            for (dx, dy, r) in ((-40, 8, 26), (-10, -10, 34), (28, 0, 28), (55, 12, 20), (0, 16, 30)):
                sky_st.append(dict(id=alloc(), color=0, width=0.0, brush='ink', opacity=1.0, closed=True, skin=None,
                                   fill=alpha(0xFFFFFFFF, 0.92 - dark), points=circle(cx + dx * s, cy + dy * s, r * s, 16)))
    layers.append(layer("bg-السماء", sky_st))
    if d['far']:
        layers.append(layer("bg-بعيد", ink_strokes(d['far'])))
    layers.append(layer("bg-المكان", ink_strokes(d['near'])))
    if dark > 0.01:
        layers.append(layer("bg-ظلام", [dict(id=alloc(), color=0, width=0.0, brush='ink', opacity=1.0, closed=True, skin=None, fill=alpha(0xFF101A3C, dark),
                                              points=[dict(x=-10, y=-10, p=1.0), dict(x=W + 10, y=-10, p=1.0), dict(x=W + 10, y=H + 10, p=1.0), dict(x=-10, y=H + 10, p=1.0)])]))
    if night > 0.9 and d['lights']:
        near_lights = [l for l in d['lights'] if not l['part'].startswith('far:')]
        if near_lights:
            layers.append(layer("bg-أضواء", ink_strokes(near_lights, tint=night)))
    if d['front']:
        layers.append(layer("fg-المقدمة", ink_strokes(d['front'])))
    meta = {"source": "Shakhbat Studio original sets", "license": "© صاحب المشروع (شخبط/ريشة)", "imported_by": "tools/import_shakhbat.py",
            "ground": str(d['ground']), "anim.ثابت": "0-47"}
    doc = dict(schema=1, name=title, width=W, height=H, fps=24, frames=48, background=bot, next_id=nid[0], layers=layers, bones=[],
               tracks=[], assets=[], ik_chains=[], meta=meta)
    pack(doc, {}, out)
    return dict(ground=d['ground'])


if __name__ == '__main__':
    if sys.argv[1] == 'char':
        print(json.dumps(convert_char(sys.argv[2], sys.argv[3])))
    else:
        print(json.dumps(convert_set(sys.argv[2], sys.argv[3], sys.argv[4], sys.argv[5])))
