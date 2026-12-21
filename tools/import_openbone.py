#!/usr/bin/env python3
"""
يحوّل مشاريع OpenBone (‎.obone‎، رخصة MIT) إلى مشاريع ريشة ‎.risha‎ حقيقية قابلة للتعديل:
- كل عظمة ← عظمة ريشة بنفس الشجرة ووضع الراحة (تحويل المحاور: OpenBone فوق=+y والزوايا بعكس عقارب الساعة بالدرجات،
  ريشة تحت=+y والزوايا راديان).
- كل مرفق صورة (region / mesh / sequence) ← طبقة صورة مربوطة بعظمة خانتها. الشبكات تُعرض كصورة صلبة (بدون تشويه) — مسجّل بالتحذيرات.
- الحركات تُشغَّل بمشغّل OpenBone الأصلي (sample.ts) وتؤخذ القيم المحلية الفعلية لكل عظمة بكل إطار (يعني IK والفيزياء
  محسوبة)، ثم تُكتب مفاتيح ريشة متتالية مع meta "anim.<اسم>" = "من-إلى". المفاتيح الزائدة تُحذف إذا الخط المستقيم يعيدها.
- ظهور المرفقات وشفافية الخانات ← قناة الشفافية للطبقة (تبديل التعابير/الأفواه)، والتسلسلات ← قناة frame.
الاستخدام: import_openbone.py <ملف.obone> <samples.json> <ملف.risha> "<العنوان>"
"""
import io, json, math, os, sys
from PIL import Image
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from import_godot_cutout import pack

MAX_BG = 1600


def trs(x, y, r, sx, sy):
    c, n = math.cos(r), math.sin(r)
    return (c * sx, n * sx, -n * sy, c * sy, x, y)


def mul(m, o):
    a, b, c, d, e, f = m; A, B, C, D, E, F = o
    return (a * A + c * B, b * A + d * B, a * C + c * D, b * C + d * D, a * E + c * F + e, b * E + d * F + f)


def app(m, x, y):
    return (m[0] * x + m[2] * y + m[4], m[1] * x + m[3] * y + m[5])


def inv(m):
    a, b, c, d, e, f = m; det = a * d - b * c
    ia, ib, ic, id_ = d / det, -b / det, -c / det, a / det
    return (ia, ib, ic, id_, -(ia * e + ic * f), -(ib * e + id_ * f))


def hexc(h, default=0xFF000000):
    if not h:
        return None
    h = h.lstrip('#')
    if len(h) == 6:
        return 0xFF000000 | int(h, 16)
    if len(h) == 8:
        return (int(h[6:8], 16) << 24) | int(h[:6], 16)
    return default


def fit_affine(src, dst):
    """أفضل تحويل أفيني (مربعات صغرى) من نقاط src إلى dst."""
    import numpy as np
    S = np.array([[x, y, 1.0] for x, y in src]); D = np.array(dst)
    sol, *_ = np.linalg.lstsq(S, D, rcond=None)
    (a, b), (c, d), (e, f) = sol
    return (a, b, c, d, e, f)


def simplify(vals, tol):
    """يرجّع أرقام الإطارات اللازمة حتى الخط المستقيم بين المفاتيح يعيد القيم ضمن tol."""
    n = len(vals)
    if n <= 2:
        return list(range(n))
    keep = [0]
    a = 0
    for i in range(2, n):
        ok = True
        for j in range(a + 1, i):
            t = (j - a) / (i - a)
            if abs(vals[a] + (vals[i] - vals[a]) * t - vals[j]) > tol:
                ok = False
                break
        if not ok:
            keep.append(i - 1)
            a = i - 1
    keep.append(n - 1)
    return keep


def convert(src, samples, out, title, credit="UX Century — OpenBone examples (MIT)", max_dim=1600, skip_slots=()):
    d = json.load(open(src, encoding='utf-8'))
    smp = json.load(open(samples, encoding='utf-8'))
    base = os.path.dirname(os.path.abspath(src))
    sk = d['skeleton']
    W, H = int(d['width']), int(d['height'])
    ox, oy = float(d.get('originX', W / 2)), float(d.get('originY', H))
    fps = int(round(float(d.get('fps', 24)))) if d.get('fps') else 24
    fps = 24
    warnings = []
    nid = [1]

    def alloc():
        i = nid[0]; nid[0] += 1; return i

    # ───── الصور ─────
    images = {im['id']: im for im in d['images']}
    asset_of, assets, blobs = {}, [], {}

    def asset(img_id):
        if img_id in asset_of:
            return asset_of[img_id]
        im = images[img_id]
        p = os.path.normpath(os.path.join(base, im['src']))
        pil = Image.open(p).convert('RGBA')
        f = 1.0
        if max(pil.size) > max_dim:
            f = max_dim / max(pil.size)
            pil = pil.resize((max(1, int(pil.width * f)), max(1, int(pil.height * f))), Image.LANCZOS)
        b = io.BytesIO(); pil.save(b, 'PNG', optimize=True)
        aid = alloc()
        assets.append(dict(id=aid, name=im.get('name', img_id), mime='image/png', width=pil.width, height=pil.height))
        blobs[aid] = b.getvalue()
        asset_of[img_id] = (aid, pil.width, pil.height)
        return asset_of[img_id]

    # ───── العظام ─────
    bone_ids = {}
    bones = []
    palette = [0xFF8E2D6F, 0xFFFF8A1E, 0xFF2E9BE6, 0xFF3DBE8B]
    for b in sk['bones']:
        bid = alloc(); bone_ids[b['id']] = bid
    for i, b in enumerate(sk['bones']):
        x, y, r = float(b['x']), -float(b['y']), -math.radians(float(b['rotation']))
        if b['parent'] is None:
            x, y = ox + float(b['x']), oy - float(b['y'])
        if b.get('inherit', 'normal') != 'normal':
            warnings.append(f"bone {b['name']}: inherit {b['inherit']} approximated as normal")
        bones.append(dict(id=bone_ids[b['id']], name=b['name'], parent=bone_ids.get(b['parent']), x=x, y=y, rot=r,
                          sx=float(b['scaleX']), sy=float(b['scaleY']), length=max(4.0, float(b.get('length') or 0)),
                          color=palette[i % 4], limit=None))
    root_ix = [i for i, b in enumerate(sk['bones']) if b['parent'] is None]
    by_id = {b['id']: bones[i] for i, b in enumerate(sk['bones'])}
    rw = {}
    def rest_world(obid):
        if obid in rw:
            return rw[obid]
        rb = by_id[obid]; ob = next(b for b in sk['bones'] if b['id'] == obid)
        m = trs(rb['x'], rb['y'], rb['rot'], rb['sx'], rb['sy'])
        if ob['parent'] is not None:
            m = mul(rest_world(ob['parent']), m)
        rw[obid] = m
        return m

    # ───── الخانات والمرفقات ← طبقات ─────
    skin = sk['skins'][0]['attachments'] if sk['skins'] else {}
    slot_ix = {s['id']: i for i, s in enumerate(sk['slots'])}
    layers, vis_layers = [], {}   # slot id -> [(attachment name, layer id)]
    seq_layers = []               # (layer id, n frames, fps, mode, offset)
    skipped = {}
    strip_cache = {}
    for s in sk['slots']:
        if any(s['name'].startswith(p) for p in skip_slots):
            continue
        atts = skin.get(s['id'], {})
        for name, a in atts.items():
            t = a['type']
            if t == 'shape':
                lid = alloc()
                m = rest_world(s['bone'])
                loc = trs(float(a.get('x', 0)), -float(a.get('y', 0)), -math.radians(float(a.get('rotation', 0))), 1, 1)
                w2, h2 = float(a.get('width', 10)) / 2, float(a.get('height', 10)) / 2
                kind = a.get('shape', 'rect')
                if kind == 'ellipse':
                    pts = [(w2 * math.cos(2 * math.pi * k / 40), h2 * math.sin(2 * math.pi * k / 40)) for k in range(40)]
                elif kind == 'polygon' and (a.get('points') or a.get('vertices')):
                    v = a.get('points') or a.get('vertices'); pts = [(v[k], -v[k + 1]) for k in range(0, len(v) - 1, 2)]
                else:
                    rr = min(float(a.get('radius', 0) or 0), w2, h2); pts = []
                    for (cx, cy, a0) in ((w2 - rr, h2 - rr, 0), (-w2 + rr, h2 - rr, 90), (-w2 + rr, -h2 + rr, 180), (w2 - rr, -h2 + rr, 270)):
                        for k in range(7 if rr > 0 else 1):
                            an = math.radians(a0 + 90 * k / 6)
                            pts.append((cx + rr * math.cos(an), cy + rr * math.sin(an)))
                wm = mul(m, loc)
                P = [dict(x=round(q[0], 3), y=round(q[1], 3), p=1.0) for q in (app(wm, x, y) for x, y in pts)]
                fill = hexc(a.get('fill')); stroke = hexc(a.get('stroke'))
                st = dict(id=alloc(), color=stroke if stroke is not None else (fill or 0xFF000000), width=float(a.get('strokeWidth', 0) or 0.01) if stroke is not None else 0.01,
                          brush="marker", opacity=1.0, points=P, fill=fill, closed=True, skin=None)
                layers.append(dict(id=lid, name=f"{s['name']}" if len(atts) == 1 else f"{s['name']} · {name}", kind="draw",
                                   visible=(s.get('attachment') == name), locked=False, opacity=1.0, blend="normal",
                                   bone=bone_ids[s['bone']], cells=[dict(frame=0, strokes=[st])], image=None, _slot=s['id']))
                vis_layers.setdefault(s['id'], []).append((name, lid))
                continue
            if t == 'mesh':
                # شبكة مرنة ← قطع صلبة: كل مثلث يروح للعظمة الأثقل بيه، وكل عظمة تاخذ قطعتها من الصورة
                aid, w, h = asset(a['image'])
                full = Image.open(io.BytesIO(blobs[aid])).convert('RGBA')
                uvs = a['uvs']; nv = len(uvs) // 2
                scene = []   # موقع كل رأس بإحداثيات المشهد (وضع الراحة)
                vb = []      # أوزان كل رأس {bone: w}
                if a.get('weights'):
                    for vw in a['weights']:
                        x = y = 0.0; ws = {}
                        for e in vw:
                            px, py = app(rest_world(e['bone']), float(e['x']), -float(e['y']))
                            x += px * e['weight']; y += py * e['weight']; ws[e['bone']] = ws.get(e['bone'], 0) + e['weight']
                        scene.append((x, y)); vb.append(ws)
                else:
                    v = a['vertices']; m = rest_world(s['bone'])
                    for k in range(nv):
                        scene.append(app(m, float(v[2 * k]), -float(v[2 * k + 1]))); vb.append({s['bone']: 1.0})
                tris = a['triangles']; seg = {}
                for k in range(0, len(tris), 3):
                    tri = tris[k:k + 3]; tot = {}
                    for vi in tri:
                        for bb, ww in vb[vi].items():
                            tot[bb] = tot.get(bb, 0) + ww
                    seg.setdefault(max(tot, key=tot.get), []).append(tri)
                from PIL import ImageDraw
                for bk, tl in seg.items():
                    mask = Image.new('L', (w, h), 0); dr = ImageDraw.Draw(mask)
                    vis = sorted({vi for tri in tl for vi in tri})
                    for tri in tl:
                        poly = [(uvs[2 * vi] * w, uvs[2 * vi + 1] * h) for vi in tri]
                        dr.polygon(poly, fill=255, outline=255)
                    from PIL import ImageFilter
                    mask = mask.filter(ImageFilter.MaxFilter(5))
                    piece = Image.new('RGBA', (w, h), (0, 0, 0, 0)); piece.paste(full, (0, 0), mask)
                    bb_ = piece.getbbox()
                    if not bb_:
                        continue
                    bx, by, bx2, by2 = bb_; crop = piece.crop(bb_); cw, ch = crop.size
                    pb = io.BytesIO(); crop.save(pb, 'PNG', optimize=True)
                    cid = alloc(); assets.append(dict(id=cid, name=f"{s['name']}-{name}-{len(assets)}", mime='image/png', width=cw, height=ch)); blobs[cid] = pb.getvalue()
                    invb = inv(rest_world(bk))
                    src_pts = [(uvs[2 * vi] * w, uvs[2 * vi + 1] * h) for vi in vis]
                    dst_pts = [app(invb, *scene[vi]) for vi in vis]
                    if len(vis) < 3:
                        continue
                    A = fit_affine(src_pts, dst_pts)
                    sxx = math.hypot(A[0], A[1]); rot = math.atan2(A[1], A[0]); syy = (A[0] * A[3] - A[1] * A[2]) / max(sxx, 1e-6)
                    cx, cy = app(A, bx + cw / 2, by + ch / 2)
                    lid = alloc()
                    layers.append(dict(id=lid, name=f"{s['name']} · {by_id[bk]['name']}", kind="image",
                                       visible=(s.get('attachment') == name), locked=False, opacity=1.0, blend="normal",
                                       bone=bone_ids[bk], cells=[], image=dict(asset=cid, regions=[[0, 0, cw, ch]], region=0, x=cx, y=cy, rot=rot, sx=sxx, sy=syy), _slot=s['id']))
                    vis_layers.setdefault(s['id'], []).append((name, lid))
                if len(seg) > 1:
                    warnings.append(f"mesh {s['name']}/{name}: split into {len(seg)} rigid pieces following their bones")
                continue
            if t not in ('region', 'sequence'):
                skipped[t] = skipped.get(t, 0) + 1
                continue
            lid = alloc()
            bone = bone_ids[s['bone']]
            if t == 'sequence':
                ims = [asset(f['image']) for f in a['frames']]
                key = tuple(i[0] for i in ims)
                if key in strip_cache:
                    sid, regs, w0, h0 = strip_cache[key]
                else:
                    # شريط واحد يجمع كل الإطارات (مصغّر إذا طويل)، وقناة frame تبدّل المنطقة
                    raw_w = sum(w for _, w, _ in ims) + 2 * len(ims)
                    fz = min(1.0, 6000 / raw_w)
                    fr_ims = [Image.open(io.BytesIO(blobs[aid])) for (aid, _, _) in ims]
                    if fz < 1.0:
                        fr_ims = [im.resize((max(1, int(im.width * fz)), max(1, int(im.height * fz))), Image.LANCZOS) for im in fr_ims]
                    strip_w = sum(im.width for im in fr_ims) + 2 * len(fr_ims); strip_h = max(im.height for im in fr_ims)
                    strip = Image.new('RGBA', (strip_w, strip_h), (0, 0, 0, 0)); regs = []; xx = 0
                    for im in fr_ims:
                        strip.paste(im, (xx, 0)); regs.append([xx, 0, im.width, im.height]); xx += im.width + 2
                    bb = io.BytesIO(); strip.save(bb, 'PNG', optimize=True)
                    sid = alloc(); assets.append(dict(id=sid, name=f"{s['name']}-{name}", mime='image/png', width=strip_w, height=strip_h)); blobs[sid] = bb.getvalue()
                    w0, h0 = fr_ims[0].width, fr_ims[0].height
                    strip_cache[key] = (sid, regs, w0, h0)
                img = dict(asset=sid, regions=regs, region=0, x=float(a['x']), y=-float(a['y']), rot=-math.radians(float(a['rotation'])),
                           sx=float(a['scaleX']) * float(a['width']) / w0, sy=float(a['scaleY']) * float(a['height']) / h0)
                seq_layers.append((lid, len(regs), float(a.get('fps', 12)), a.get('mode', 'loop'), int(a.get('offset', 0))))
            elif t == 'region':
                aid, w, h = asset(a['image'])
                img = dict(asset=aid, regions=[[0, 0, w, h]], region=0, x=float(a['x']), y=-float(a['y']), rot=-math.radians(float(a['rotation'])),
                           sx=float(a['scaleX']) * float(a['width']) / w, sy=float(a['scaleY']) * float(a['height']) / h)
            layers.append(dict(id=lid, name=f"{s['name']}" if len(atts) == 1 else f"{s['name']} · {name}", kind="image",
                               visible=(s.get('attachment') == name), locked=False, opacity=1.0, blend="normal",
                               bone=bone, cells=[], image=img, _slot=s['id']))
            vis_layers.setdefault(s['id'], []).append((name, lid))
    for k, v in skipped.items():
        warnings.append(f"{v} {k} attachment(s) not converted")
    # ترتيب الرسم: ترتيب الخانات الأصلي
    layers.sort(key=lambda l: slot_ix[l['_slot']])

    # ───── الحركات (عينات المشغّل الأصلي) ─────
    tracks = {}
    meta = {}
    start = 0
    nb = len(sk['bones'])
    slots = sk['slots']
    for an in smp['anims']:
        fr = an['frames']
        n = len(fr)
        meta[f"anim.{an['name']}"] = f"{start}-{start + n - 1}"
        for bi in range(nb):
            bid = bone_ids[sk['bones'][bi]['id']]
            isroot = bi in root_ix
            ch = {
                'x': [(ox + f['b'][bi][0]) if isroot else f['b'][bi][0] for f in fr],
                'y': [(oy - f['b'][bi][1]) if isroot else -f['b'][bi][1] for f in fr],
                'rot': [-math.radians(f['b'][bi][2]) for f in fr],
                'sx': [f['b'][bi][3] for f in fr],
                'sy': [f['b'][bi][4] for f in fr],
            }
            # الزاوية متصلة (بدون قفزات 2π)
            r = ch['rot']
            for k in range(1, len(r)):
                while r[k] - r[k - 1] > math.pi: r[k] -= 2 * math.pi
                while r[k] - r[k - 1] < -math.pi: r[k] += 2 * math.pi
            for c, vals in ch.items():
                tol = 0.0015 if c in ('rot', 'sx', 'sy') else 0.15
                for k in simplify(vals, tol):
                    tracks.setdefault(('bone', bid, c), []).append(dict(frame=float(start + k), value=round(vals[k], 5), interp={"kind": "linear"}))
        # الظهور والشفافية
        for si, s in enumerate(slots):
            for (name, lid) in vis_layers.get(s['id'], []):
                vals = [(f['s'][si][1] if f['s'][si][0] == name else 0.0) for f in fr]
                for k in simplify(vals, 0.01):
                    interp = {"kind": "step"} if k + 1 < n and ((vals[k] == 0) != (vals[min(n - 1, k + 1)] == 0)) else {"kind": "linear"}
                    tracks.setdefault(('layer', lid, 'opacity'), []).append(dict(frame=float(start + k), value=round(vals[k], 4), interp=interp))
        start += n
    total = max(1, start)
    # التسلسلات: تبديل الإطار على طول الخط الزمني
    for (lid, nfr, sfps, mode, off) in seq_layers:
        keys = []
        for f in range(total):
            c = int(f / fps * sfps) + off
            if mode == 'pingPong' and nfr > 1:
                p = c % (2 * nfr - 2); c = p if p < nfr else 2 * nfr - 2 - p
            elif mode in ('once', 'hold', 'holdLast'):
                c = min(c, nfr - 1)
            else:
                c = c % nfr
            if not keys or keys[-1]['value'] != c:
                keys.append(dict(frame=float(f), value=float(c), interp={"kind": "step"}))
        tracks[('layer', lid, 'frame')] = keys
    # إذا الطبقة ظاهرة طول الوقت ما نحتاج مفاتيح شفافية
    for key in list(tracks):
        if key[0] == 'layer' and key[2] == 'opacity' and all(k['value'] == 1.0 for k in tracks[key]):
            del tracks[key]
    out_tracks = [dict(target={"type": t, "id": i}, channel=c, keys=sorted(k, key=lambda x: x['frame'])) for (t, i, c), k in tracks.items()]
    for l in layers:
        l.pop('_slot', None)
        if ('layer', l['id'], 'opacity') in tracks:
            l['visible'] = True
    bg = d.get('background') or '#ffffff'
    bgc = 0xFF000000 | int(bg.lstrip('#')[:6], 16)
    meta.update({"source": "UXCentury/open-bone examples", "license": "MIT", "copyright": "Copyright (c) 2026 UX Century and OpenBone contributors",
                 "imported_by": "tools/import_openbone.py", "warnings": "; ".join(warnings)})
    used = {l['image']['asset'] for l in layers if l.get('image')}
    assets = [a for a in assets if a['id'] in used]
    blobs = {k: v for k, v in blobs.items() if k in used}
    doc = dict(schema=1, name=title, width=W, height=H, fps=fps, frames=total, background=bgc, next_id=nid[0],
               layers=layers, bones=bones, tracks=out_tracks, assets=assets, ik_chains=[], meta=meta)
    pack(doc, blobs, out)
    return warnings


if __name__ == '__main__':
    kw = {}
    if len(sys.argv) > 5: kw['max_dim'] = int(sys.argv[5])
    if len(sys.argv) > 6: kw['skip_slots'] = tuple(x for x in sys.argv[6].split(',') if x)
    w = convert(sys.argv[1], sys.argv[2], sys.argv[3], sys.argv[4], **kw)
    print(sys.argv[3], os.path.getsize(sys.argv[3]), 'warnings:', w)
