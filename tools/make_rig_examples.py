#!/usr/bin/env python3
"""يولّد أمثلة ريشة الأصلية للعظام والعصي: شخصيات مرسومة بطبقات منفصلة → هيكل تلقائي → حركة بمفاتيح العصي.
كل شيء يمر عبر محرك ريشة (أداة risha)، فالأمثلة نفسها اختبار حقيقي للنظام.
الاستخدام: python3 tools/make_rig_examples.py RISHA_BIN app/src/test/resources/rigs  (شخصيات هندسية للاختبار فقط، مو ضمن المشاريع الجاهزة)
"""
import json, math, os, subprocess, sys, tempfile

BIN, OUT = sys.argv[1], sys.argv[2]
os.makedirs(OUT, exist_ok=True)
_id = [100000]


def nid():
    _id[0] += 1
    return _id[0]


def ellipse(cx, cy, rx, ry, rot=0.0, n=40):
    c, s = math.cos(rot), math.sin(rot)
    return [{"x": cx + rx * math.cos(t) * c - ry * math.sin(t) * s, "y": cy + rx * math.cos(t) * s + ry * math.sin(t) * c, "p": 1.0}
            for t in [2 * math.pi * i / n for i in range(n)]]


def capsule(x0, y0, x1, y1, r, n=10):
    """شكل كبسولة (طرف) من نقطة لنقطة — نقاط كثيرة على الطول حتى ينثني بنعومة."""
    a = math.atan2(y1 - y0, x1 - x0)
    L = math.hypot(x1 - x0, y1 - y0)
    nx, ny = -math.sin(a), math.cos(a)
    pts = []
    for i in range(n + 1):
        t = i / n
        pts.append((x0 + (x1 - x0) * t + nx * r, y0 + (y1 - y0) * t + ny * r))
    # نصف دائرة نهائية ثم الضلع الثاني ثم نصف دائرة البداية
    for i in range(1, 8):
        t = math.pi / 2 - math.pi * i / 8
        pts.append((x1 + r * (math.cos(a) * math.cos(t) - math.sin(a) * math.sin(t)), y1 + r * (math.sin(a) * math.cos(t) + math.cos(a) * math.sin(t))))
    for i in range(n + 1):
        t = 1 - i / n
        pts.append((x0 + (x1 - x0) * t - nx * r, y0 + (y1 - y0) * t - ny * r))
    for i in range(1, 8):
        t = -math.pi / 2 - math.pi * i / 8
        pts.append((x0 + r * (math.cos(a) * math.cos(t) - math.sin(a) * math.sin(t)), y0 + r * (math.sin(a) * math.cos(t) + math.cos(a) * math.sin(t))))
    return [{"x": x, "y": y, "p": 1.0} for x, y in pts]


def stroke(points, fill, line=0xFF3A2418, width=4.0):
    return {"id": nid(), "color": line, "width": width, "brush": "ink", "opacity": 1.0, "points": points, "fill": fill, "closed": True}


class Builder:
    def __init__(self):
        self.steps = []
        self.layers = []

    def layer(self, name, *strokes):
        lid = nid()
        self.layers.append({"id": lid, "name": name, "kind": "draw", "visible": True, "locked": False, "opacity": 1.0,
                            "blend": "normal", "cells": [{"frame": 0, "strokes": list(strokes)}]})
        return lid


def make(name, title, w, h, frames, build, animate, extra=None):
    path = os.path.join(OUT, name + ".risha")
    subprocess.run([BIN, "new", path, title, str(w), str(h), "24", str(frames)], check=True, capture_output=True)
    b = Builder()
    build(b)
    steps = []
    # نبدّل الطبقة الافتراضية بطبقات الشخصية (أمر واحد قابل للتراجع)
    steps.append({"m": "exec", "a": {"op": "batch", "cmds": [{"op": "insert_layer", "index": i, "layer": l} for i, l in enumerate(b.layers)] + [{"op": "remove_layer", "id": 1}]}})
    steps.append({"m": "auto_build_skeleton", "a": {}})
    steps += extra or []
    with tempfile.NamedTemporaryFile("w", suffix=".json", delete=False) as f:
        json.dump(steps, f, ensure_ascii=False)
    r = subprocess.run([BIN, "run", path, f.name, path], capture_output=True, text=True)
    if r.returncode:
        sys.exit(r.stderr)
    # المفاتيح تحتاج معرّفات العصي بعد البناء
    keys = animate(path)
    if keys:
        with tempfile.NamedTemporaryFile("w", suffix=".json", delete=False) as f:
            json.dump(keys, f, ensure_ascii=False)
        r = subprocess.run([BIN, "run", path, f.name, path], capture_output=True, text=True)
        if r.returncode:
            sys.exit(r.stderr)
    print(name, "ok")
    return path


def ctl_ids(path):
    import zipfile
    z = zipfile.ZipFile(path)
    doc = json.loads(z.read("document/document.json"))
    return {c["name"]: c["id"] for c in doc.get("controllers", [])}


def key(cid, frame, x, y):
    return {"m": "controller_release", "a": {"id": cid, "x": x, "y": y, "key": True, "frame": frame}}


# ---------- كلب (عرض جانبي) ----------
FUR, FUR2, DARK = 0xFFE8A25A, 0xFFC98242, 0xFF3A2418


def dog(b):
    b.layer("رجل خلفية يسار", stroke(capsule(440, 410, 440, 560, 17), FUR2))
    b.layer("رجل أمامية يسار", stroke(capsule(690, 410, 690, 560, 17), FUR2))
    b.layer("ذيل", stroke(capsule(380, 330, 280, 250, 13), FUR))
    b.layer("جسم", stroke(ellipse(560, 365, 195, 72), FUR))
    b.layer("رجل خلفية يمين", stroke(capsule(480, 415, 480, 565, 18), FUR))
    b.layer("رجل أمامية يمين", stroke(capsule(650, 415, 650, 565, 18), FUR))
    b.layer("رأس", stroke(ellipse(800, 255, 78, 62), FUR), stroke(ellipse(858, 282, 34, 24), 0xFFF3D2A8),
            stroke(ellipse(884, 270, 11, 9), DARK, DARK, 2), stroke(ellipse(812, 236, 9, 11), DARK, DARK, 2))
    b.layer("أذن", stroke(capsule(770, 215, 745, 290, 16), FUR2))


def dog_anim(path):
    c = ctl_ids(path)
    k = []
    for f in range(0, 97, 6):
        s = 1 if (f // 6) % 2 == 0 else -1
        k.append(key(c["الذيل"], f, 0.8 * s, -0.3))
    for f in range(0, 97, 12):
        s = 1 if (f // 12) % 2 == 0 else -1
        k.append(key(c["الرجل الأمامية اليمنى"], f, 0.55 * s, 0.4))
        k.append(key(c["الرجل الخلفية اليسرى"], f, 0.55 * s, -0.4))
        k.append(key(c["الرجل الأمامية اليسرى"], f, -0.55 * s, 0.4))
        k.append(key(c["الرجل الخلفية اليمنى"], f, -0.55 * s, -0.4))
        k.append(key(c["الجسم"], f, 0.0, -0.25 if s > 0 else 0.1))
    for f, x, y in [(0, 0, 0), (30, 0.4, 0.4), (54, 0.4, 0.4), (72, -0.3, -0.3), (96, 0, 0)]:
        k.append(key(c["الرأس"], f, x, y))
    return k


# ---------- إنسان (أمامي) ----------
SKIN, SHIRT, PANTS = 0xFFF2C29A, 0xFF2EA8E6, 0xFF5B124F


def human(b):
    b.layer("ذراع يمين", stroke(capsule(575, 260, 560, 420, 18), SHIRT))
    b.layer("رجل يمين", stroke(capsule(610, 430, 605, 640, 22), PANTS))
    b.layer("رجل يسار", stroke(capsule(670, 430, 675, 640, 22), PANTS))
    b.layer("جسم", stroke(ellipse(640, 345, 62, 110), SHIRT))
    b.layer("ذراع يسار", stroke(capsule(705, 260, 720, 420, 18), SHIRT))
    b.layer("رأس", stroke(ellipse(640, 175, 62, 70), SKIN), stroke(ellipse(618, 170, 7, 9), DARK, DARK, 2),
            stroke(ellipse(662, 170, 7, 9), DARK, DARK, 2), stroke(ellipse(640, 205, 18, 6), 0xFFB5473A, DARK, 2))
    b.layer("شعر", stroke(ellipse(640, 128, 66, 32), 0xFF3A2418))


def human_anim(path):
    c = ctl_ids(path)
    k = []
    for f, x in [(0, 0), (24, 0.9), (48, -0.9), (72, 0.9), (96, 0)]:
        k.append(key(c["الذراع اليسرى"], f, -x, 0.6))
        k.append(key(c["الذراع اليمنى"], f, x, -0.6))
    for f, x, y in [(0, 0, 0), (24, 0.5, 0.2), (48, -0.5, 0.2), (72, 0.3, -0.2), (96, 0, 0)]:
        k.append(key(c["الرأس"], f, x, y))
    for f, y in [(0, 0), (12, 0.5), (24, 0), (36, 0.5), (48, 0), (60, 0.5), (72, 0), (84, 0.5), (96, 0)]:
        k.append(key(c["الجسم"], f, 0, y))
    return k


# ---------- طير ----------
FEATHER, FEATHER2 = 0xFFF43D4E, 0xFFC92A3A


def bird(b):
    b.layer("جناح يمين", stroke(ellipse(595, 318, 105, 36, -0.5), FEATHER2))
    b.layer("ذيل", stroke(capsule(520, 395, 410, 440, 20), FEATHER2))
    b.layer("رجل يمين", stroke(capsule(620, 440, 615, 540, 7), 0xFFFF8A1E))
    b.layer("رجل يسار", stroke(capsule(660, 440, 665, 540, 7), 0xFFFF8A1E))
    b.layer("جسم", stroke(ellipse(640, 390, 120, 75), FEATHER))
    b.layer("رأس", stroke(ellipse(760, 290, 58, 52), FEATHER), stroke(ellipse(775, 280, 8, 8), DARK, DARK, 2))
    b.layer("منقار", stroke([{"x": 810, "y": 280, "p": 1}, {"x": 860, "y": 298, "p": 1}, {"x": 810, "y": 312, "p": 1}], 0xFFFFB31A))
    b.layer("جناح يسار", stroke(ellipse(675, 318, 110, 38, -0.6), FEATHER2))


def bird_anim(path):
    c = ctl_ids(path)
    k = []
    for f in range(0, 97, 8):
        s = 1 if (f // 8) % 2 == 0 else -1
        k.append(key(c["الجناح الأيسر"], f, 0.3 * s, -0.9 * s))
        k.append(key(c["الجناح الأيمن"], f, 0.3 * s, -0.9 * s))
    for f, x in [(0, 0), (32, 0.6), (64, -0.4), (96, 0)]:
        k.append(key(c["الرأس"], f, x, 0))
        k.append(key(c["الذيل"], f, -x, 0.3))
    return k


make("rig_dog", "كلب بالعصي", 1280, 720, 96, dog, dog_anim)
make("rig_human", "إنسان بالعصي", 1280, 720, 96, human, human_anim)
make("rig_bird", "طير بالعصي", 1280, 720, 96, bird, bird_anim)
