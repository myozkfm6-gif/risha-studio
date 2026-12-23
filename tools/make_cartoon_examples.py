#!/usr/bin/env python3
"""أمثلة ريشة الكارتونية الأصلية (مرسومة هنا، بدون أصول خارجية):
- «زعتر»: شخصية كاريكاتير، كل جزء بطبقة، 34 عظمة، شعر ووشاح وأذنين بفيزياء نوابض، حركة تلويح ونطّة ورمشة.
- مشاهد: بيت، شارع، مدينة، حديقة — طبقات منفصلة (سماء، غيوم تمشي، شمس، أشجار تتمايل...).

الطريقة: كل جزء يترسم SVG ← محرك ريشة يستورده (خطوط متجهية + تدرجات) ← نضيف العظام والمفاتيح والفيزياء
ونعيد الحفظ عبر المحرك نفسه (فالملف يتحقق منه المحرك).
الاستخدام: python3 tools/make_cartoon_examples.py RISHA_BIN OUT_DIR
"""
import json, math, os, subprocess, sys, tempfile, zipfile

BIN, OUT = sys.argv[1], sys.argv[2]
os.makedirs(OUT, exist_ok=True)
W, H = 1280, 720
K = 1.0
INK = "#2a1b2d"


def svg_doc(groups, defs=""):
    body = "".join(f'<g id="{name}">{content}</g>' for name, content in groups)
    return f'<svg xmlns="http://www.w3.org/2000/svg" width="{W}" height="{H}" viewBox="0 0 {W} {H}"><defs>{defs}</defs>{body}</svg>'


def import_svg(svg, path):
    with tempfile.NamedTemporaryFile("w", suffix=".svg", delete=False) as f:
        f.write(svg)
    r = subprocess.run([BIN, "import", f.name, path], capture_output=True, text=True)
    if r.returncode:
        sys.exit(r.stderr)


def load(path):
    z = zipfile.ZipFile(path)
    return {n: z.read(n) for n in z.namelist()}


def save(path, files, doc):
    files = dict(files)
    files["document/document.json"] = json.dumps(doc, ensure_ascii=False).encode()
    tmp = path + ".tmp"
    with zipfile.ZipFile(tmp, "w", zipfile.ZIP_DEFLATED) as z:
        for n, b in files.items():
            z.writestr(n, b)
    # نمرره بالمحرك: يقراه ويتحقق ويحفظه بصيغته الرسمية
    with tempfile.NamedTemporaryFile("w", suffix=".json", delete=False) as f:
        json.dump([], f)
    r = subprocess.run([BIN, "run", tmp, f.name, path], capture_output=True, text=True)
    os.remove(tmp)
    if r.returncode:
        sys.exit(r.stderr)


def grad(id_, stops, x1=0, y1=0, x2=0, y2=1, radial=False):
    s = "".join(f'<stop offset="{o}" stop-color="{c}"/>' for o, c in stops)
    if radial:
        return f'<radialGradient id="{id_}" cx="0.4" cy="0.35" r="0.7">{s}</radialGradient>'
    return f'<linearGradient id="{id_}" x1="{x1}" y1="{y1}" x2="{x2}" y2="{y2}">{s}</linearGradient>'


def P(d, fill, sw=5, stroke=INK, extra=""):
    st = f' stroke="{stroke}" stroke-width="{sw}" stroke-linejoin="round" stroke-linecap="round"' if sw else ""
    return f'<path d="{d}" fill="{fill}"{st} {extra}/>'


def E(cx, cy, rx, ry, fill, sw=5, stroke=INK):
    st = f' stroke="{stroke}" stroke-width="{sw}"' if sw else ""
    return f'<ellipse cx="{cx}" cy="{cy}" rx="{rx}" ry="{ry}" fill="{fill}"{st}/>'


def limb(x0, y0, x1, y1, r0, r1, fill, sw=5):
    """طرف بشكل حبّة: عريض بالمفصل ويضعف، بنهايات مدورة (تتداخل بالمفاصل فما تبين فجوات)."""
    a = math.atan2(y1 - y0, x1 - x0)
    nx, ny = -math.sin(a), math.cos(a)
    p = lambda x, y: f"{x:.1f} {y:.1f}"
    d = (f"M {p(x0 + nx * r0, y0 + ny * r0)} L {p(x1 + nx * r1, y1 + ny * r1)} "
         f"A {r1} {r1} 0 0 0 {p(x1 - nx * r1, y1 - ny * r1)} L {p(x0 - nx * r0, y0 - ny * r0)} "
         f"A {r0} {r0} 0 0 0 {p(x0 + nx * r0, y0 + ny * r0)} Z")
    return P(d, fill, sw)


# ------------------------------------------------------------------ زعتر
SKIN = "url(#skin)"
HAIR = "url(#hair)"


def zaatar_parts():
    defs = (grad("skin", [(0, "#ffd9b8"), (1, "#f2a97e")], radial=True)
            + grad("hair", [(0, "#ff8a3d"), (0.5, "#e8562a"), (1, "#a83418")])
            + grad("shirt", [(0, "#3fc1c9"), (0.55, "#2a9bb5"), (1, "#1f6f8f")])
            + grad("pants", [(0, "#5b4a9e"), (1, "#3a2d6e")])
            + grad("scarf", [(0, "#ffd23f"), (0.5, "#ffb627"), (1, "#f08a24")], 0, 0, 1, 0)
            + grad("shoe", [(0, "#ff5d73"), (1, "#c22f4d")])
            + grad("bg", [(0, "#bfe9ff"), (0.6, "#e9f8ff"), (1, "#fff6e0")]))
    parts = []
    # الخلفية: سماء ناعمة وأرض بتدرج
    parts.append(("خلفية", f'<rect x="0" y="0" width="{W}" height="{H}" fill="url(#bg)"/>'
                  + P("M 0 640 Q 320 600 640 630 T 1280 620 L 1280 720 L 0 720 Z", "#9be37a", 0)
                  + E(640, 668, 150, 18, "#2a1b2d22", 0)))
    # شعر خلفي (يتأرجح بنابض)
    parts.append(("شعر خلفي", P("M 548 200 C 520 260 530 330 560 360 C 575 330 590 300 600 270 Z", HAIR, 5)
                  + P("M 732 200 C 760 260 750 330 720 360 C 705 330 690 300 680 270 Z", HAIR, 5)))
    # الذراع الخلفية (يمين الشخصية = يسار الشاشة)
    parts.append(("عضد خلفي", limb(578, 392, 548, 452, 22, 18, "url(#shirt)")))
    parts.append(("ساعد خلفي", limb(548, 452, 536, 510, 17, 14, SKIN)))
    parts.append(("كف خلفي", E(534, 526, 20, 22, SKIN) + P("M 520 520 Q 512 536 522 546", "none", 4)))
    # الرجل الخلفية
    parts.append(("فخذ خلفي", limb(610, 520, 604, 578, 24, 21, "url(#pants)")))
    parts.append(("ساق خلفي", limb(604, 578, 600, 630, 20, 17, "url(#pants)")))
    parts.append(("حذاء خلفي", P("M 574 626 Q 572 652 600 656 L 640 656 Q 652 640 628 626 Z", "url(#shoe)", 5)))
    # الوشاح (ذيل خلفي بنابض: ثلاث قطع)
    parts.append(("وشاح 1", P("M 676 372 Q 716 370 736 384 L 730 410 Q 706 398 680 398 Z", "url(#scarf)", 5)))
    parts.append(("وشاح 2", P("M 728 384 Q 762 392 784 410 L 772 432 Q 752 416 724 408 Z", "url(#scarf)", 5)))
    parts.append(("وشاح 3", P("M 776 410 Q 808 424 826 448 L 808 462 Q 796 442 768 430 Z", "url(#scarf)", 5)
                  + P("M 806 454 L 822 476 M 814 448 L 834 466", "none", 4, "#c96b17")))
    # الجسم
    parts.append(("جسم", P("M 596 380 Q 640 362 684 380 Q 704 450 690 524 Q 640 540 590 524 Q 576 450 596 380 Z", "url(#shirt)", 6)
                  + P("M 604 470 Q 640 484 676 470", "none", 4, "#1a5d78")
                  + E(640, 420, 9, 9, "#ffd23f", 3) + E(640, 452, 9, 9, "#ffd23f", 3)))
    parts.append(("رقبة الوشاح", P("M 600 372 Q 640 392 682 372 Q 690 392 680 402 Q 640 420 600 402 Q 590 392 600 372 Z", "url(#scarf)", 5)))
    # الرجل الأمامية
    parts.append(("فخذ أمامي", limb(664, 520, 672, 578, 25, 22, "url(#pants)")))
    parts.append(("ساق أمامي", limb(672, 578, 676, 630, 21, 18, "url(#pants)")))
    parts.append(("حذاء أمامي", P("M 650 626 Q 646 654 676 658 L 722 658 Q 736 640 706 626 Z", "url(#shoe)", 5)
                  + P("M 664 640 L 712 640", "none", 3, "#ffffff")))
    # الرأس (كبير: أسلوب الكاريكاتير، الرأس ثلث الطول)
    parts.append(("أذن يسار", E(522, 262, 24, 32, SKIN) + E(526, 264, 10, 16, "#f0907a", 0)))
    parts.append(("أذن يمين", E(758, 262, 24, 32, SKIN) + E(754, 264, 10, 16, "#f0907a", 0)))
    parts.append(("رأس", P("M 640 118 C 730 118 772 180 768 262 C 764 336 712 372 640 372 C 568 372 516 336 512 262 C 508 180 550 118 640 118 Z", SKIN, 6)
                  + E(568, 300, 24, 14, "#ff8a8a66", 0) + E(712, 300, 24, 14, "#ff8a8a66", 0)))
    parts.append(("عين يسار", E(596, 246, 30, 36, "#ffffff", 5)))
    parts.append(("عين يمين", E(684, 246, 30, 36, "#ffffff", 5)))
    parts.append(("بؤبؤ يسار", E(602, 252, 14, 18, "#2a1b2d", 0) + E(607, 244, 5, 6, "#ffffff", 0)))
    parts.append(("بؤبؤ يمين", E(690, 252, 14, 18, "#2a1b2d", 0) + E(695, 244, 5, 6, "#ffffff", 0)))
    if False: parts.append(("جفن يسار", P("M 564 226 Q 596 200 628 226 L 628 216 Q 596 188 564 216 Z", SKIN, 4)))
    if False: parts.append(("جفن يمين", P("M 652 226 Q 684 200 716 226 L 716 216 Q 684 188 652 216 Z", SKIN, 4)))
    parts.append(("حاجب يسار", P("M 566 198 Q 596 178 626 194", "none", 9, "#8c2f14")))
    parts.append(("حاجب يمين", P("M 654 194 Q 684 178 714 198", "none", 9, "#8c2f14")))
    parts.append(("أنف", P("M 640 262 C 676 262 684 300 652 306 C 628 310 614 290 626 272 Z", "#f4a07a", 5)
                  + E(650, 278, 6, 4, "#ffffff99", 0)))
    parts.append(("فم", P("M 600 322 Q 640 356 682 318 Q 676 344 640 350 Q 608 348 600 322 Z", "#8c1d3a", 5)
                  + P("M 618 338 Q 640 352 662 338 Q 652 346 640 347 Q 628 346 618 338 Z", "#ff7a8a", 0)))
    parts.append(("غرة", P("M 528 210 C 520 130 600 92 664 104 C 724 112 770 150 764 212 C 740 184 712 170 690 168 "
                           "C 700 190 690 200 680 202 C 668 174 640 162 616 166 C 624 186 612 196 600 198 C 592 176 570 170 556 176 "
                           "C 548 190 540 200 528 210 Z", HAIR, 6)))
    parts.append(("خصلة 1", P("M 616 108 C 604 74 618 44 650 36 C 640 58 646 82 660 104 Z", HAIR, 5)))
    parts.append(("خصلة 2", P("M 650 104 C 660 70 690 56 716 64 C 696 76 686 92 684 112 Z", HAIR, 5)))
    # الذراع الأمامية (تلوّح)
    parts.append(("عضد أمامي", limb(700, 392, 742, 430, 23, 19, "url(#shirt)")))
    parts.append(("ساعد أمامي", limb(742, 430, 780, 470, 18, 15, SKIN)))
    parts.append(("كف أمامي", E(792, 482, 22, 24, SKIN) + P("M 806 468 Q 820 470 816 486", "none", 4)
                  + P("M 780 466 Q 772 456 780 448", "none", 4)))
    return defs, parts


# العظام: (الاسم، الأب، من، إلى) بإحداثيات المشهد بوضع الراحة
ZBONES = [
    ("الحوض", None, (640, 520), (640, 470)),
    ("الظهر", "الحوض", (640, 470), (640, 420)),
    ("الصدر", "الظهر", (640, 420), (640, 378)),
    ("الرقبة", "الصدر", (640, 378), (640, 352)),
    ("الرأس", "الرقبة", (640, 352), (640, 150)),
    ("شعر خلفي يسار", "الرأس", (570, 220), (560, 350)),
    ("شعر خلفي يمين", "الرأس", (710, 220), (720, 350)),
    ("خصلة 1", "الرأس", (640, 108), (644, 40)),
    ("خصلة 2", "الرأس", (668, 106), (712, 64)),
    ("غرة", "الرأس", (640, 130), (640, 200)),
    ("أذن يسار", "الرأس", (540, 262), (500, 262)),
    ("أذن يمين", "الرأس", (740, 262), (780, 262)),
    ("عين يسار", "الرأس", (596, 246), (596, 214)),
    ("عين يمين", "الرأس", (684, 246), (684, 214)),
    ("حاجب يسار", "الرأس", (596, 190), (626, 192)),
    ("حاجب يمين", "الرأس", (684, 190), (714, 196)),
    ("فك", "الرأس", (640, 300), (640, 350)),
    ("وشاح 1", "الصدر", (680, 386), (732, 396)),
    ("وشاح 2", "وشاح 1", (732, 396), (778, 420)),
    ("وشاح 3", "وشاح 2", (778, 420), (816, 456)),
    ("كتف أمامي", "الصدر", (690, 390), (700, 392)),
    ("عضد أمامي", "كتف أمامي", (700, 392), (742, 430)),
    ("ساعد أمامي", "عضد أمامي", (742, 430), (780, 470)),
    ("كف أمامي", "ساعد أمامي", (780, 470), (800, 494)),
    ("كتف خلفي", "الصدر", (590, 390), (578, 392)),
    ("عضد خلفي", "كتف خلفي", (578, 392), (548, 452)),
    ("ساعد خلفي", "عضد خلفي", (548, 452), (536, 510)),
    ("كف خلفي", "ساعد خلفي", (536, 510), (532, 540)),
    ("فخذ أمامي", "الحوض", (664, 520), (672, 578)),
    ("ساق أمامي", "فخذ أمامي", (672, 578), (676, 630)),
    ("قدم أمامي", "ساق أمامي", (676, 630), (716, 646)),
    ("فخذ خلفي", "الحوض", (610, 520), (604, 578)),
    ("ساق خلفي", "فخذ خلفي", (604, 578), (600, 630)),
    ("قدم خلفي", "ساق خلفي", (600, 630), (630, 644)),
]
# كل طبقة على أي عظمة
ZBIND = {
    "شعر خلفي": "الرأس", "عضد خلفي": "عضد خلفي", "ساعد خلفي": "ساعد خلفي", "كف خلفي": "كف خلفي",
    "فخذ خلفي": "فخذ خلفي", "ساق خلفي": "ساق خلفي", "حذاء خلفي": "قدم خلفي",
    "وشاح 1": "وشاح 1", "وشاح 2": "وشاح 2", "وشاح 3": "وشاح 3", "جسم": "الظهر", "رقبة الوشاح": "الصدر",
    "فخذ أمامي": "فخذ أمامي", "ساق أمامي": "ساق أمامي", "حذاء أمامي": "قدم أمامي",
    "أذن يسار": "أذن يسار", "أذن يمين": "أذن يمين", "رأس": "الرأس", "عين يسار": "عين يسار", "عين يمين": "عين يمين",
    "بؤبؤ يسار": "عين يسار", "بؤبؤ يمين": "عين يمين", "جفن يسار": "عين يسار", "جفن يمين": "عين يمين",
    "حاجب يسار": "حاجب يسار", "حاجب يمين": "حاجب يمين", "أنف": "الرأس", "فم": "فك", "غرة": "غرة",
    "خصلة 1": "خصلة 1", "خصلة 2": "خصلة 2",
    "عضد أمامي": "عضد أمامي", "ساعد أمامي": "ساعد أمامي", "كف أمامي": "كف أمامي",
}
ZPART = {"رأس": "head", "جسم": "torso", "غرة": "hair", "شعر خلفي": "hair", "خصلة 1": "hair", "خصلة 2": "hair",
         "عضد أمامي": "arm_r", "ساعد أمامي": "arm_r", "كف أمامي": "hand_r", "عضد خلفي": "arm_l", "ساعد خلفي": "arm_l", "كف خلفي": "hand_l",
         "فخذ أمامي": "leg_r", "ساق أمامي": "leg_r", "حذاء أمامي": "foot_r", "فخذ خلفي": "leg_l", "ساق خلفي": "leg_l", "حذاء خلفي": "foot_l",
         "خلفية": "background"}


def build_bones(doc, spec, start_id):
    """يحول عظام بإحداثيات المشهد لعظام محلية (موقع وزاوية نسبةً للأب).
    المستورد ممكن يكبّر الرسم لمقاس المشروع، فنكبّر العظام بنفس النسبة."""
    k = doc["width"] / W
    spec = [(n, p, (a[0] * k, a[1] * k), (b[0] * k, b[1] * k)) for n, p, a, b in spec]
    world = {}
    out = []
    nid = start_id
    for name, parent, (x0, y0), (x1, y1) in spec:
        ang = math.atan2(y1 - y0, x1 - x0)
        ln = max(math.hypot(x1 - x0, y1 - y0), 4.0)
        if parent:
            pid, px, py, pa = world[parent]
            dx, dy = x0 - px, y0 - py
            c, s = math.cos(-pa), math.sin(-pa)
            lx, ly, lr = dx * c - dy * s, dx * s + dy * c, ang - pa
        else:
            pid, lx, ly, lr = None, x0, y0, ang
        world[name] = (nid, x0, y0, ang)
        out.append({"id": nid, "name": name, "parent": pid, "x": lx, "y": ly, "rot": lr, "sx": 1.0, "sy": 1.0, "length": ln, "color": 0})
        nid += 1
    doc["bones"] = out
    return {n: (v[0], v[3]) for n, v in world.items()}, nid


def track(doc, target, tid, channel, keys, interp="ease"):
    doc["tracks"].append({"target": {"type": target, "id": tid}, "channel": channel,
                          "keys": [{"frame": float(f), "value": float(v), "interp": {"kind": interp}} for f, v in keys]})


def make_zaatar():
    path = os.path.join(OUT, "cartoon_zaatar.risha")
    defs, parts = zaatar_parts()
    import_svg(svg_doc(parts, defs), path)
    files = load(path)
    doc = json.loads(files["document/document.json"])
    doc["name"] = "زعتر — شخصية كاريكاتير بالعظام والفيزياء"
    doc["fps"], doc["frames"] = 24, 120
    doc["background"] = 0xFFFFFFFF
    bones, nid = build_bones(doc, ZBONES, max(doc["next_id"], 1000))
    for l in doc["layers"]:
        b = ZBIND.get(l["name"])
        if b:
            l["bone"] = bones[b][0]
        if l["name"] in ZPART:
            l["part"] = ZPART[l["name"]]
    doc["character"] = "human"
    doc["tracks"] = []
    B = lambda n: bones[n][0]
    rest = {b["id"]: b["rot"] for b in doc["bones"]}
    R = lambda n, d: rest[B(n)] + math.radians(d)
    F = doc["frames"]
    # نطّة خفيفة وتمايل (ملاحظة كتب التحريك: الجسم يسبق والرأس يتأخر = تداخل الحركة)
    hip_y = next(b["y"] for b in doc["bones"] if b["id"] == B("الحوض"))
    k = doc["width"] / W
    track(doc, "bone", B("الحوض"), "y", [(f, hip_y + k * (10 if (f // 12) % 2 else -4)) for f in range(0, F + 1, 12)])
    track(doc, "bone", B("الظهر"), "rot", [(f, R("الظهر", 3 * math.sin(f / F * 4 * math.pi))) for f in range(0, F + 1, 10)])
    track(doc, "bone", B("الصدر"), "rot", [(f, R("الصدر", 4 * math.sin(f / F * 4 * math.pi - 0.6))) for f in range(0, F + 1, 10)])
    track(doc, "bone", B("الرأس"), "rot", [(f, R("الرأس", 7 * math.sin(f / F * 4 * math.pi - 1.2))) for f in range(0, F + 1, 10)])
    # تلويح باليد الأمامية: العضد يرتفع والساعد يتأرجح
    track(doc, "bone", B("عضد أمامي"), "rot", [(0, R("عضد أمامي", 0)), (14, R("عضد أمامي", -72)), (106, R("عضد أمامي", -72)), (120, R("عضد أمامي", 0))])
    track(doc, "bone", B("ساعد أمامي"), "rot", [(0, R("ساعد أمامي", 0))] + [(f, R("ساعد أمامي", -48 + (16 if (f // 10) % 2 else -16))) for f in range(14, 107, 10)] + [(120, R("ساعد أمامي", 0))])
    track(doc, "bone", B("كف أمامي"), "rot", [(f, R("كف أمامي", 15 if (f // 10) % 2 else -15)) for f in range(14, 107, 10)])
    track(doc, "bone", B("عضد خلفي"), "rot", [(f, R("عضد خلفي", 8 * math.sin(f / F * 4 * math.pi))) for f in range(0, F + 1, 12)])
    # الركبتين تنثني ويا النطّة
    track(doc, "bone", B("فخذ أمامي"), "rot", [(f, R("فخذ أمامي", -6 if (f // 12) % 2 else 2)) for f in range(0, F + 1, 12)])
    track(doc, "bone", B("ساق أمامي"), "rot", [(f, R("ساق أمامي", 10 if (f // 12) % 2 else -2)) for f in range(0, F + 1, 12)])
    track(doc, "bone", B("فخذ خلفي"), "rot", [(f, R("فخذ خلفي", 6 if (f // 12) % 2 else -2)) for f in range(0, F + 1, 12)])
    track(doc, "bone", B("ساق خلفي"), "rot", [(f, R("ساق خلفي", -8 if (f // 12) % 2 else 2)) for f in range(0, F + 1, 12)])
    # رمشة (الجفن ينزل: العين تتسطح) مرتين، والحواجب ترتفع ويا الابتسامة، والفم يفتح
    for eye in ("عين يسار", "عين يمين"):
        track(doc, "bone", B(eye), "sx", [(0, 1), (40, 1), (43, 0.12), (46, 1), (88, 1), (91, 0.12), (94, 1), (F, 1)], "linear")
    for br in ("حاجب يسار", "حاجب يمين"):
        y0 = next(b["y"] for b in doc["bones"] if b["id"] == B(br))
        track(doc, "bone", B(br), "y", [(0, y0), (14, y0 - 10 * k), (60, y0 - 10 * k), (70, y0), (F, y0)])
    track(doc, "bone", B("فك"), "sx", [(f, 1.0 + (0.25 if (f // 8) % 2 else 0)) for f in range(14, 107, 8)] + [(F, 1.0)])
    # فيزياء: الشعر والخصل والوشاح والأذنين نوابض (يتأخرون ويرتدون مع الجاذبية والريح)
    fx = []
    for n, stiff, damp, grav, wind in [("خصلة 1", 0.18, 0.25, 0.6, 0.4), ("خصلة 2", 0.18, 0.25, 0.6, 0.4), ("غرة", 0.35, 0.4, 0.3, 0.2),
                                       ("شعر خلفي يسار", 0.2, 0.3, 0.8, 0.3), ("شعر خلفي يمين", 0.2, 0.3, 0.8, 0.3),
                                       ("وشاح 1", 0.25, 0.3, 0.9, 0.8), ("وشاح 2", 0.16, 0.25, 0.9, 1.0), ("وشاح 3", 0.1, 0.2, 0.9, 1.2),
                                       ("أذن يسار", 0.45, 0.45, 0.2, 0.0), ("أذن يمين", 0.45, 0.45, 0.2, 0.0)]:
        fx.append({"type": "spring", "id": nid, "bone": B(n), "stiffness": stiff, "damping": damp, "gravity": grav, "wind": wind, "influence": 1.0})
        nid += 1
    doc["fx"] = fx
    doc["next_id"] = nid + 10
    doc["meta"] = {"credit": "ريشة (رسم أصلي)", "license": "CC0"}
    save(path, files, doc)
    print("cartoon_zaatar ok", len(doc["bones"]), "bones", len(doc["layers"]), "layers")


# ------------------------------------------------------------------ المشاهد
def cloud(x, y, s, fill="#ffffff"):
    return P(f"M {x} {y} c {-40*s} 0 {-46*s} {-44*s} {-8*s} {-48*s} c {6*s} {-36*s} {62*s} {-40*s} {74*s} {-8*s} "
             f"c {26*s} {-24*s} {72*s} {-6*s} {64*s} {26*s} c {34*s} {4*s} {30*s} {32*s} {0} {32*s} Z", fill, 4, "#9cc7e6")


def tree(x, y, s=1.0, leaf="url(#leaf)"):
    return (P(f"M {x-12*s} {y} Q {x-8*s} {y-60*s} {x-14*s} {y-110*s} L {x+14*s} {y-110*s} Q {x+8*s} {y-60*s} {x+12*s} {y} Z", "url(#trunk)", 5)
            + E(x, y - 150 * s, 70 * s, 62 * s, leaf) + E(x - 46 * s, y - 118 * s, 44 * s, 38 * s, leaf) + E(x + 48 * s, y - 120 * s, 46 * s, 40 * s, leaf)
            + E(x - 18 * s, y - 172 * s, 22 * s, 16 * s, "#ffffff44", 0))


def house(x, y, w, h, wall, roof, door="#8c4a2f"):
    return (P(f"M {x} {y} L {x} {y-h} L {x+w} {y-h} L {x+w} {y} Z", wall, 5)
            + P(f"M {x-18} {y-h+4} L {x+w/2} {y-h-w*0.45} L {x+w+18} {y-h+4} Z", roof, 5)
            + P(f"M {x+w*0.4} {y} L {x+w*0.4} {y-h*0.45} Q {x+w*0.5} {y-h*0.55} {x+w*0.6} {y-h*0.45} L {x+w*0.6} {y} Z", door, 5)
            + E(x + w * 0.56, y - h * 0.22, 4, 4, "#ffd23f", 0)
            + P(f"M {x+w*0.1} {y-h*0.75} h {w*0.2} v {h*0.22} h {-w*0.2} Z", "url(#glass)", 4)
            + P(f"M {x+w*0.7} {y-h*0.75} h {w*0.2} v {h*0.22} h {-w*0.2} Z", "url(#glass)", 4))


def building(x, y, w, h, fill, win="#ffe58a"):
    s = P(f"M {x} {y} L {x} {y-h} L {x+w} {y-h} L {x+w} {y} Z", fill, 5)
    rows, cols = int(h // 46), max(1, int(w // 38))
    for r in range(rows - 1):
        for c in range(cols):
            wx = x + 12 + c * (w - 24) / cols
            wy = y - h + 18 + r * 46
            s += P(f"M {wx:.0f} {wy:.0f} h {(w-24)/cols-12:.0f} v 24 h {-((w-24)/cols-12):.0f} Z", win if (r * 3 + c) % 4 else "#7d8fb8", 3)
    return s


SCENE_DEFS = (grad("sky", [(0, "#7cc8ff"), (0.6, "#bfe7ff"), (1, "#ffeec2")]) + grad("dusk", [(0, "#4b3f8f"), (0.5, "#f27d72"), (1, "#ffcf7a")])
              + grad("leaf", [(0, "#8fe066"), (0.6, "#4cb84a"), (1, "#2f8a3e")], radial=True) + grad("trunk", [(0, "#a8673f"), (1, "#6e3d22")], 0, 0, 1, 0)
              + grad("glass", [(0, "#d8f3ff"), (1, "#7fc6ec")]) + grad("sun", [(0, "#fff7b0"), (0.5, "#ffd23f"), (1, "#ffa62b")], radial=True)
              + grad("grass", [(0, "#a6eb7c"), (1, "#5cbf4d")]) + grad("road", [(0, "#6b6f80"), (1, "#4a4d5c")])
              + grad("water", [(0, "#7fd4ff"), (1, "#3c9ad6")]))


def scene(name, title, groups, anim, frames=120):
    path = os.path.join(OUT, name + ".risha")
    import_svg(svg_doc(groups, SCENE_DEFS), path)
    files = load(path)
    doc = json.loads(files["document/document.json"])
    doc["name"] = title
    doc["fps"], doc["frames"] = 24, frames
    doc["tracks"] = []
    ids = {l["name"]: l["id"] for l in doc["layers"]}
    for l in doc["layers"]:
        if l["name"] in ("سماء", "أرض", "شارع"):
            l["part"] = "background"
    global K
    K = doc["width"] / W
    anim(doc, ids, frames)
    doc["meta"] = {"credit": "ريشة (رسم أصلي)", "license": "CC0"}
    save(path, files, doc)
    print(name, "ok", len(doc["layers"]), "layers")


def drift(doc, lid, dx, frames, dy=0.0):
    k = doc["width"] / W
    dx, dy = dx * k, dy * k
    track(doc, "layer", lid, "x", [(0, 0), (frames, dx)], "linear")
    if dy:
        track(doc, "layer", lid, "y", [(f, dy * math.sin(f / frames * 2 * math.pi)) for f in range(0, frames + 1, 15)])


def sway(doc, lids_pivots, deg, frames, phase=0.0):
    sc = doc["width"] / W
    for k, (lid, pv) in enumerate(lids_pivots):
        for l in doc["layers"]:
            if l["id"] == lid:
                l["pivot"] = [pv[0] * sc, pv[1] * sc]
        track(doc, "layer", lid, "rot", [(f, math.radians(deg) * math.sin(f / frames * 4 * math.pi + phase + k)) for f in range(0, frames + 1, 10)])


def make_scenes():
    # بيت بالريف
    g = [("سماء", f'<rect width="{W}" height="{H}" fill="url(#sky)"/>'),
         ("شمس", E(1080, 130, 62, 62, "url(#sun)", 4, "#f29b2b")),
         ("غيوم", cloud(200, 150, 1.0) + cloud(640, 110, 0.8)),
         ("تلال", P("M 0 520 Q 260 400 520 500 T 1040 470 T 1280 480 L 1280 720 L 0 720 Z", "#8fd86e", 0)),
         ("أرض", P("M 0 600 Q 640 560 1280 600 L 1280 720 L 0 720 Z", "url(#grass)", 0)),
         ("بيت", house(470, 620, 300, 200, "#fff2c9", "#e0533d") + P("M 700 420 h 30 v -70 h -30 Z", "#b0503a", 4)),
         ("دخان", E(715, 330, 16, 14, "#ffffffcc", 0) + E(728, 300, 20, 17, "#ffffffaa", 0) + E(744, 266, 24, 20, "#ffffff88", 0)),
         ("شجرة", tree(260, 640, 1.1)),
         ("سياج", "".join(P(f"M {x} 640 v -50 l 12 -14 l 12 14 v 50 Z", "#ffffff", 4) for x in range(840, 1240, 40))
                  + P("M 830 600 H 1250 M 830 628 H 1250", "none", 5)),
         ("زهور", "".join(E(x, 668 + (x % 3) * 6, 9, 9, c, 3) + E(x, 668 + (x % 3) * 6, 3, 3, "#ffd23f", 0)
                          for x, c in zip(range(80, 1240, 70), ["#ff5d73", "#ffb627", "#b267ff", "#ff7ab6"] * 5)))]

    def a1(doc, ids, F):
        drift(doc, ids["غيوم"], 220, F, 6)
        track(doc, "layer", ids["دخان"], "y", [(0, 0), (F, -40 * K)], "linear")
        track(doc, "layer", ids["دخان"], "opacity", [(0, 1), (F * 0.7, 0.8), (F, 0.2)], "linear")
        track(doc, "layer", ids["شمس"], "sx", [(f, 1 + (0.04 if (f // 20) % 2 else 0)) for f in range(0, F + 1, 20)])
        sway(doc, [(ids["شجرة"], (260, 640))], 2.5, F)
        sway(doc, [(ids["زهور"], (640, 700))], 1.0, F, 1.0)
    scene("cartoon_house", "بيت كارتوني بالريف", g, a1)

    # شارع
    g = [("سماء", f'<rect width="{W}" height="{H}" fill="url(#sky)"/>'),
         ("غيوم", cloud(300, 120, 0.9) + cloud(900, 160, 1.1)),
         ("بيوت", house(60, 520, 220, 170, "#ffd6a5", "#d94f5c") + house(330, 520, 240, 190, "#caffbf", "#4361ee")
                  + house(620, 520, 230, 160, "#a0c4ff", "#f3722c") + house(900, 520, 260, 200, "#ffc6ff", "#7b2cbf")),
         ("رصيف", P(f"M 0 520 H {W} V 560 H 0 Z", "#d9d2c5", 4)),
         ("شارع", P(f"M 0 560 H {W} V 720 H 0 Z", "url(#road)", 0)
                  + "".join(P(f"M {x} 636 h 70 v 10 h -70 Z", "#ffffff", 0) for x in range(30, 1280, 150))),
         ("أعمدة إنارة", "".join(P(f"M {x} 540 V 360 Q {x} 330 {x+40} 330", "none", 8, "#3d3d55") + E(x + 46, 336, 16, 10, "#ffe58a", 4) for x in (290, 860))),
         ("سيارة", P("M 120 640 Q 118 596 160 590 L 210 560 Q 230 548 290 550 L 330 586 Q 380 590 380 640 Z", "#ff5d73", 5)
                   + P("M 222 568 L 284 566 L 312 590 L 206 592 Z", "url(#glass)", 4)
                   + E(180, 642, 24, 24, "#2a1b2d", 4, INK) + E(180, 642, 9, 9, "#c9c9d6", 0) + E(322, 642, 24, 24, "#2a1b2d", 4, INK) + E(322, 642, 9, 9, "#c9c9d6", 0)
                   + E(370, 612, 8, 6, "#fff3a0", 3)),
         ("طيور", "".join(P(f"M {x} {y} q 12 -12 24 0 q 12 -12 24 0", "none", 4) for x, y in [(500, 90), (560, 120), (610, 80)]))]

    def a2(doc, ids, F):
        drift(doc, ids["غيوم"], 160, F, 5)
        track(doc, "layer", ids["سيارة"], "x", [(0, -400 * K), (F, 1300 * K)], "linear")
        track(doc, "layer", ids["سيارة"], "y", [(f, -2 * K if (f // 3) % 2 else 0) for f in range(0, F + 1, 3)], "step")
        drift(doc, ids["طيور"], -260, F, 14)
    scene("cartoon_street", "شارع كارتوني", g, a2)

    # مدينة بالغروب
    g = [("سماء", f'<rect width="{W}" height="{H}" fill="url(#dusk)"/>'),
         ("شمس", E(640, 470, 110, 110, "url(#sun)", 0)),
         ("مباني بعيدة", "".join(P(f"M {x} 560 V {560-h} H {x+w} V 560 Z", "#6a4c93", 0) for x, w, h in [(0, 120, 240), (110, 90, 320), (190, 140, 200), (320, 100, 360), (410, 160, 260), (560, 120, 300), (670, 150, 380), (810, 110, 230), (910, 140, 330), (1040, 120, 270), (1150, 130, 350)])),
         ("مباني", building(40, 620, 160, 330, "#3a506b") + building(230, 620, 130, 420, "#5bc0be") + building(390, 620, 190, 280, "#e07a5f")
                   + building(830, 620, 170, 380, "#81b29a") + building(1030, 620, 200, 300, "#3d405b")),
         ("برج", P("M 640 620 L 640 200 L 660 150 L 680 200 L 680 620 Z", "#f2cc8f", 5) + P("M 660 150 V 90", "none", 4) + E(660, 86, 8, 8, "#ff5d73", 3)),
         ("شارع", P(f"M 0 620 H {W} V 720 H 0 Z", "url(#road)", 0) + "".join(P(f"M {x} 668 h 60 v 8 h -60 Z", "#ffd23f", 0) for x in range(20, 1280, 130))),
         ("نجوم", "".join(E(x, y, 3, 3, "#ffffff", 0) for x, y in [(120, 60), (300, 120), (480, 50), (820, 90), (1000, 40), (1180, 110), (700, 30)]))]

    def a3(doc, ids, F):
        track(doc, "layer", ids["شمس"], "y", [(0, 0), (F, 90 * K)], "linear")
        track(doc, "layer", ids["نجوم"], "opacity", [(0, 0), (F, 1)], "linear")
        track(doc, "layer", ids["مباني"], "opacity", [(f, 1 if (f // 6) % 5 else 0.85) for f in range(0, F + 1, 6)], "step")
    scene("cartoon_city", "مدينة كارتونية بالغروب", g, a3)

    # حديقة
    g = [("سماء", f'<rect width="{W}" height="{H}" fill="url(#sky)"/>'),
         ("شمس", E(160, 120, 56, 56, "url(#sun)", 4, "#f29b2b")),
         ("غيوم", cloud(560, 130, 0.9) + cloud(1000, 100, 0.7)),
         ("أرض", P("M 0 470 Q 640 430 1280 470 L 1280 720 L 0 720 Z", "url(#grass)", 0)),
         ("بحيرة", E(900, 600, 260, 70, "url(#water)", 5, "#2f7fb3") + P("M 760 596 q 20 -8 40 0 M 920 620 q 20 -8 40 0", "none", 4, "#ffffff")),
         ("شجرة يسار", tree(230, 520, 1.3)),
         ("شجرة يمين", tree(1130, 500, 1.0)),
         ("مقعد", P("M 440 560 h 200 v 18 h -200 Z", "#c0723f", 4) + P("M 440 530 h 200 v 16 h -200 Z", "#c0723f", 4)
                  + P("M 456 578 v 40 M 624 578 v 40", "none", 8, "#3d3d55")),
         ("زهور", "".join(E(x, 660 + (x * 7 % 30), 10, 10, c, 3) + E(x, 660 + (x * 7 % 30), 4, 4, "#ffd23f", 0)
                          for x, c in zip(range(40, 700, 45), ["#ff5d73", "#ffb627", "#b267ff", "#ff7ab6", "#ffffff"] * 4))),
         ("فراشة", P("M 700 380 q -30 -40 -40 0 q 10 30 40 0 q 30 -40 40 0 q -10 30 -40 0 Z", "#ff9f1c", 4) + P("M 700 370 v 24", "none", 4))]

    def a4(doc, ids, F):
        drift(doc, ids["غيوم"], 180, F, 6)
        sway(doc, [(ids["شجرة يسار"], (230, 520)), (ids["شجرة يمين"], (1130, 500))], 2.0, F)
        track(doc, "layer", ids["فراشة"], "x", [(f, 160 * K * math.sin(f / F * 2 * math.pi)) for f in range(0, F + 1, 8)])
        track(doc, "layer", ids["فراشة"], "y", [(f, 40 * K * math.sin(f / F * 6 * math.pi)) for f in range(0, F + 1, 6)])
        for l in doc["layers"]:
            if l["name"] == "فراشة":
                l["pivot"] = [700 * K, 380 * K]
        track(doc, "layer", ids["فراشة"], "sx", [(f, 1 if (f // 3) % 2 else 0.35) for f in range(0, F + 1, 3)], "step")
        sway(doc, [(ids["زهور"], (370, 700))], 1.2, F, 0.5)
    scene("cartoon_garden", "حديقة كارتونية", g, a4)


make_zaatar()
make_scenes()
