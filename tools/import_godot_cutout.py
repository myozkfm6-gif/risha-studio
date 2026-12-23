#!/usr/bin/env python3
"""
يحوّل شخصيات Godot 3 المقطّعة (pigdevstudio/cutout_characters، رخصة MIT) إلى مشاريع ‎.risha‎ حقيقية:
كل Sprite يصبح عظمة + طبقة صورة مربوطة بها، وكل حركة (Animation .tres) تصبح مفاتيح على الخط الزمني
متتالية (وقوف، مشي، قفز...)، مع تبديل المناطق (region_rect) كقناة frame.

الاستخدام: import_godot_cutout.py <مجلد source> <مجلد الإخراج>
"""
import io, json, math, os, re, sys, zipfile

FPS = 24
W, H = 1280, 720
GD_SECTION = re.compile(r'^\[(\w+)([^\]]*)\]\s*$')
ATTR = re.compile(r'(\w+)=("([^"]*)"|[^\s\]]+)')


def parse_value(v):
    v = v.strip()
    if v.startswith('Vector2('):
        a = [float(x) for x in v[8:-1].split(',')]
        return tuple(a)
    if v.startswith('Rect2('):
        return tuple(float(x) for x in v[6:-1].split(','))
    if v.startswith('ExtResource('):
        return ('ext', int(v[12:-1].strip()))
    if v.startswith('SubResource('):
        return ('sub', int(v[12:-1].strip()))
    if v.startswith('NodePath('):
        return v[10:-2]
    if v in ('true', 'false'):
        return v == 'true'
    if v.startswith('"'):
        return v.strip('"')
    try:
        return float(v)
    except ValueError:
        return v


def parse_keys_block(text):
    """يقرأ كتلة keys = { "times": ..., "transitions": ..., "update": 0, "values": [...] }"""
    times = [float(x) for x in re.search(r'"times":\s*PoolRealArray\(([^)]*)\)', text).group(1).split(',') if x.strip()]
    trans = [float(x) for x in re.search(r'"transitions":\s*PoolRealArray\(([^)]*)\)', text).group(1).split(',') if x.strip()]
    upd = int(re.search(r'"update":\s*(\d+)', text).group(1))
    vals_s = re.search(r'"values":\s*\[(.*)\]\s*$', text, re.S).group(1)
    vals = []
    for m in re.finditer(r'Vector2\([^)]*\)|Rect2\([^)]*\)|-?[\d.e+-]+', vals_s):
        vals.append(parse_value(m.group(0)))
    return times, trans, upd, vals


def parse_godot(path):
    """يرجع (ext_resources, sections). كل قسم: (kind, attrs, props)."""
    sections = []
    cur = None
    lines = open(path, encoding='utf-8').read().split('\n')
    i = 0
    while i < len(lines):
        ln = lines[i]
        m = GD_SECTION.match(ln)
        if m:
            attrs = {a: (b[1:-1] if b.startswith('"') else b) for a, b, _ in ATTR.findall(m.group(2))}
            cur = (m.group(1), attrs, {})
            sections.append(cur)
        elif cur is not None and ' = ' in ln and not ln.startswith(' '):
            k, v = ln.split(' = ', 1)
            if v.strip() == '{':
                buf = []
                i += 1
                while lines[i].strip() != '}':
                    buf.append(lines[i]); i += 1
                cur[2][k.strip()] = ('keys', '\n'.join(buf))
            else:
                cur[2][k.strip()] = parse_value(v)
        i += 1
    return sections


def anim_from_props(props):
    length = float(props.get('length', 1.0))
    loop = bool(props.get('loop', False))
    tracks = []
    n = 0
    while f'tracks/{n}/path' in props:
        p = props[f'tracks/{n}/path']
        kb = props.get(f'tracks/{n}/keys')
        node, prop = p.rsplit(':', 1) if ':' in p else (p, '')
        # قنوات القيم الي نفهمها بس (موضع، دوران، حجم، منطقة الصورة)؛ قنوات الأصوات والدوال والألوان تنترك
        if kb and kb[0] == 'keys' and prop in ('position', 'rotation_degrees', 'scale', 'region_rect') and props.get(f'tracks/{n}/type', 'value') == 'value':
            times, trans, upd, vals = parse_keys_block(kb[1])
            tracks.append(dict(node=node, prop=prop, times=times, trans=trans, update=upd, values=vals,
                               enabled=props.get(f'tracks/{n}/enabled', True)))
        n += 1
    return dict(length=length, loop=loop, tracks=tracks)


def interp_of(c):
    if abs(c - 1.0) < 1e-6:
        return {"kind": "linear"}
    if c == 0:
        return {"kind": "step"}
    return {"kind": "pow", "c": round(c, 4)}


def convert(char_dir, scene_path, out_dir, title, sequence, root='sprites', res_root=None, scale=3.4, source=None, out_name=None, anim_scene=None):
    res_root = res_root or os.path.dirname(os.path.dirname(char_dir))
    secs = parse_godot(scene_path)
    ext = {int(a['id']): a for k, a, _ in secs if k == 'ext_resource'}
    subs = {int(a['id']): p for k, a, p in secs if k == 'sub_resource'}
    nodes = [(a, p) for k, a, p in secs if k == 'node']
    anims = {}
    # حركات من مشهد ثاني بنفس الهيكل (مثلاً شخصية ما عندها غير الوقفة)
    anim_nodes = nodes
    anim_subs = subs
    anim_ext = ext
    if anim_scene:
        asecs = parse_godot(anim_scene)
        anim_ext = {int(a['id']): a for k, a, _ in asecs if k == 'ext_resource'}
        anim_subs = {int(a['id']): p for k, a, p in asecs if k == 'sub_resource'}
        anim_nodes = [(a, p) for k, a, p in asecs if k == 'node']
    for a, p in anim_nodes:
        if a.get('type') == 'AnimationPlayer':
            for k, v in p.items():
                if k.startswith('anims/'):
                    name = k[6:]
                    if v[0] == 'ext':
                        res = os.path.join(res_root, anim_ext[v[1]]['path'].replace('res://', ''))
                        rp = parse_godot(res)
                        anims[name] = anim_from_props([pp for kk, _, pp in rp if kk == 'resource'][0])
                    else:
                        anims[name] = anim_from_props(anim_subs[v[1]])

    # ───── الأصول ─────
    next_id = [1]
    def alloc():
        i = next_id[0]; next_id[0] += 1; return i
    assets = {}   # ext id -> (asset id, png bytes, w, h, name)
    ups = {}      # ext id -> معامل دقة الصورة
    for eid, a in ext.items():
        if a.get('type') == 'Texture':
            png_path = os.path.join(res_root, a['path'].replace('res://', ''))
            if png_path.endswith('.svg'):
                # Godot يحوّل SVG لصورة بمقياس ملف ‎.import‎ (مناطق region_rect بهذا المقياس)
                sc = 1.0
                if os.path.exists(png_path + '.import'):
                    m = re.search(r'svg/scale=([\d.]+)', open(png_path + '.import').read())
                    if m: sc = float(m.group(1))
                import cairosvg
                # نرسم الـSVG بدقة أعلى (UP) حتى تبقى الشخصية حادة لما تتكبر، والمناطق تتضرب بنفس المعامل
                up = max(1.0, min(6.0, scale * 1.5))   # دقة الرسم = حجم العرض × 1.5 حتى التكبير بالتطبيق يبقى حاد
                ups[eid] = up
                data = cairosvg.svg2png(url=png_path, scale=sc * up)
            else:
                data = open(png_path, 'rb').read()
            w, h = int.from_bytes(data[16:20], 'big'), int.from_bytes(data[20:24], 'big')
            assets[eid] = (alloc(), data, w, h, os.path.basename(png_path))

    # ───── العظام ─────
    # الصور + نقاط الارتكاز (Position2D) داخل الشخصية: كلها عظام، والصور بس تصير طبقات
    sprites = [(a, p) for a, p in nodes if a.get('type') == 'Sprite' or (a.get('type') == 'Position2D' and a.get('parent', '.') != '.')]
    path_of = {}
    for a, p in sprites:
        par = a.get('parent', '.')
        path_of[(par + '/' + a['name']) if par != '.' else a['name']] = (a, p)
    root_id = alloc()
    # جذر يضع الشخصية في وسط المشهد بحجم مناسب
    bones = [dict(id=root_id, name="الجذر", parent=None, x=W / 2, y=H * 0.86, rot=0.0, sx=scale, sy=scale, length=40.0, color=0xFF5B124F, limit=None)]
    bone_of = {root: root_id}
    order = []   # (z, seq, path)
    palette = [0xFFFF8A1E, 0xFFF43D4E, 0xFF9B2C7A, 0xFF2EA8E6]
    rest = {}    # (path, prop) -> قيمة الراحة
    seq = [0]

    def visit(parent_path, z_parent):
        kids = [(pth, ap) for pth, ap in path_of.items() if pth.rsplit('/', 1)[0] == parent_path]
        behind = [k for k in kids if k[1][1].get('show_behind_parent')]
        front = [k for k in kids if not k[1][1].get('show_behind_parent')]
        return behind, front

    def add(pth, z_parent):
        a, p = path_of[pth]
        par_path = pth.rsplit('/', 1)[0]
        pos = p.get('position', (0.0, 0.0))
        rot = float(p.get('rotation', 0.0))
        sc = p.get('scale', (1.0, 1.0))
        rr = p.get('region_rect', (0, 0, 1, 1))
        bid = alloc()
        bone_of[pth] = bid
        bones.append(dict(id=bid, name=a['name'], parent=bone_of[par_path], x=pos[0], y=pos[1], rot=rot, sx=sc[0], sy=sc[1],
                          length=round(max(rr[2], rr[3]) * 0.55, 2), color=palette[len(bones) % 4], limit=None))
        rest[(pth, 'position')] = pos
        rest[(pth, 'rotation_degrees')] = math.degrees(rot)
        rest[(pth, 'scale')] = sc
        z = z_parent + int(p.get('z_index', 0))
        behind, front = visit(pth, z)
        for k, _ in behind:
            add(k, z)
        seq[0] += 1
        order.append((z, seq[0], pth))
        for k, _ in front:
            add(k, z)

    b0, f0 = visit(root, 0)
    for k, _ in b0 + f0:
        add(k, 0)
    order.sort()

    layers = []
    layer_of = {}
    regions_of = {}
    up_of = {}
    for z, _, pth in order:
        a, p = path_of[pth]
        if not isinstance(p.get('texture'), tuple) or not p.get('visible', True):
            continue
        tex = p['texture'][1]
        aid = assets[tex][0]
        up = ups.get(tex, 1.0)
        rr = [v * up for v in p['region_rect']] if 'region_rect' in p else [0, 0, assets[tex][2], assets[tex][3]]
        up_of[pth] = up
        off = p.get('offset', (0.0, 0.0))
        lid = alloc()
        regions_of[pth] = [rr]
        layer_of[pth] = lid
        layers.append(dict(id=lid, name=a['name'], kind="image", visible=True, locked=False, opacity=1.0, blend="normal",
                           bone=bone_of[pth], cells=[], image=dict(asset=aid, regions=regions_of[pth], region=0,
                                                                   x=off[0], y=off[1], rot=0.0, sx=1.0 / up, sy=1.0 / up)))
    # ───── الحركات متتالية ─────
    for an in anims.values():
        for t in an['tracks']:
            if t['node'] not in bone_of and (root + '/' + t['node']) in bone_of:
                t['node'] = root + '/' + t['node']
    tracks = {}   # (target type, id, channel) -> keys
    def push(target, channel, frame, value, interp):
        tracks.setdefault((target[0], target[1], channel), []).append(dict(frame=round(frame, 4), value=value, interp=interp))

    animated = set()
    for name in sequence:
        for t in anims.get(name, {}).get('tracks', []):
            animated.add((t['node'], t['prop']))
    meta = {}
    start = 0
    for name, reps in sequence.items():
        an = anims.get(name)
        if not an:
            continue
        seg = max(1, round(an['length'] * FPS))
        total = seg * reps
        meta[f"anim.{name}"] = f"{start}-{start + total - 1}"
        have = {(t['node'], t['prop']): t for t in an['tracks'] if t['enabled']}
        for key in animated:
            node, prop = key
            if node not in bone_of:
                continue
            t = have.get(key)
            for r in range(reps):
                base = start + r * seg
                if t is None:
                    # قناة غير مستخدمة في هذه الحركة: ترجع لوضع الراحة
                    rv0 = rest.get(key, [x / up_of.get(node, 1.0) for x in regions_of.get(node, [[0]])[0]] if prop == 'region_rect' else 0.0)
                    if node == root:
                        rv0 = {'position': (0.0, 0.0), 'scale': (1.0, 1.0)}.get(prop, 0.0)
                    vals = [(0.0, rv0, 1.0)]
                else:
                    vals = list(zip(t['times'], t['values'], t['trans']))
                    if an['loop'] and vals and vals[-1][0] < an['length'] - 1e-4:
                        vals.append((an['length'], vals[0][1], 1.0))
                for (tm, v, tr) in vals:
                    fr = base + tm * FPS
                    if fr > base + seg - 1e-3 and r < reps - 1:
                        continue  # المفتاح الأخير يساوي بداية التكرار التالي
                    ip = {"kind": "step"} if (t is not None and t['update'] == 1) or prop == 'region_rect' else interp_of(tr)
                    bid = bone_of[node]
                    if node == root:
                        # الجذر يحمل توسيط الشخصية ومقياسها: حركته تنضاف فوقها
                        if prop == 'position' and isinstance(v, (tuple, list)):
                            v = (W / 2 + v[0] * scale, H * 0.86 + v[1] * scale)
                        elif prop == 'scale':
                            v = (v[0] * scale, v[1] * scale) if isinstance(v, (tuple, list)) else (float(v) * scale, float(v) * scale)
                    if prop == 'position':
                        if not isinstance(v, (tuple, list)): continue
                        push(('bone', bid), 'x', fr, v[0], ip); push(('bone', bid), 'y', fr, v[1], ip)
                    elif prop == 'rotation_degrees':
                        push(('bone', bid), 'rot', fr, math.radians(v), ip)
                    elif prop == 'scale':
                        if not isinstance(v, (tuple, list)): v = (float(v), float(v))
                        push(('bone', bid), 'sx', fr, v[0], ip); push(('bone', bid), 'sy', fr, v[1], ip)
                    elif prop == 'region_rect' and node in layer_of:
                        regs = regions_of[node]
                        rv = [x * up_of.get(node, 1.0) for x in v]
                        if rv not in regs:
                            regs.append(rv)
                        push(('layer', layer_of[node]), 'frame', fr, float(regs.index(rv)), {"kind": "step"})
        start += total
    frames = max(start, 1)
    out_tracks = []
    for (tt, tid, ch), keys in sorted(tracks.items()):
        keys.sort(key=lambda k: k['frame'])
        dedup = []
        for k in keys:
            if dedup and abs(dedup[-1]['frame'] - k['frame']) < 1e-4:
                dedup[-1] = k
            else:
                dedup.append(k)
        out_tracks.append(dict(target={"type": tt, "id": tid}, channel=ch, keys=dedup))

    # خلفية مرسومة بخطوط ريشة: أرض بسيطة
    ground_id = alloc()
    ground = dict(id=ground_id, name="الأرض", kind="draw", visible=True, locked=False, opacity=1.0, blend="normal", bone=None, image=None,
                  cells=[dict(frame=0, strokes=[dict(id=alloc(), color=0xFFF5D9B8, width=2.0, brush="marker", opacity=1.0,
                                                     points=[dict(x=0, y=H * 0.86, p=1), dict(x=W, y=H * 0.86, p=1), dict(x=W, y=H, p=1), dict(x=0, y=H, p=1)],
                                                     fill=0xFFF5D9B8, closed=True, skin=None),
                                                dict(id=alloc(), color=0xFF5B124F, width=5.0, brush="ink", opacity=1.0,
                                                     points=[dict(x=40, y=H * 0.86, p=0.6), dict(x=W / 2, y=H * 0.86, p=1), dict(x=W - 40, y=H * 0.86, p=0.6)],
                                                     fill=None, closed=False, skin=None)])])
    meta.update(source or {"source": "pigdevstudio/cutout_characters", "license": "MIT", "copyright": "Copyright (c) 2018 Pigdev Studio"})
    meta["imported_by"] = "tools/import_godot_cutout.py"
    doc = dict(schema=1, name=title, width=W, height=H, fps=FPS, frames=frames, background=0xFFFFF6EE, next_id=next_id[0],
               layers=[ground] + layers, bones=bones, tracks=out_tracks,
               assets=[dict(id=v[0], name=v[4], mime="image/png", width=v[2], height=v[3]) for v in assets.values()],
               ik_chains=[], meta=meta)
    return pack(doc, {v[0]: v[1] for v in assets.values()}, os.path.join(out_dir, (out_name or os.path.basename(char_dir.rstrip('/'))) + ".risha"))


def pack(doc, blobs, path):
    manifest = dict(format="risha", schema=1, app_version="tools-1", name=doc['name'], width=doc['width'], height=doc['height'],
                    fps=doc['fps'], frames=doc['frames'], assets=len(doc['assets']))
    with zipfile.ZipFile(path, 'w') as z:
        z.writestr('manifest.json', json.dumps(manifest, ensure_ascii=False, indent=1), zipfile.ZIP_DEFLATED)
        z.writestr('document/document.json', json.dumps(doc, ensure_ascii=False), zipfile.ZIP_DEFLATED)
        for aid, b in blobs.items():
            z.writestr(f'assets/{aid}.bin', b, zipfile.ZIP_STORED)
        z.writestr('journal/README.txt', 'journal: محجوز لسجل الاستعادة.\n', zipfile.ZIP_DEFLATED)
    return path


CHARS = {
    "fox": ("fox_cutout_character.tscn", "الثعلب"),
    "alpaca": ("alpaca_cutout_character.tscn", "الألبكة"),
    "goat": ("goat_character.tscn", "الماعز"),
    "ox": ("ox_character.tscn", "الثور"),
    "pig": ("pig_character.tscn", "الخنزير"),
    "mouse": ("mouse_character.tscn", "الفأر"),
}
SEQ = {"idle": 2, "walk": 4, "jump": 1, "fall": 1, "dash": 2}

if __name__ == '__main__':
    src, out = sys.argv[1], sys.argv[2]
    os.makedirs(out, exist_ok=True)
    for d, (scene, title) in CHARS.items():
        p = convert(os.path.join(src, d) + '/', os.path.join(src, d, scene), out, title, SEQ)
        print(p, os.path.getsize(p))
