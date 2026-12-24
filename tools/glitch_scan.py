#!/usr/bin/env python3
"""فاحص القفزات: يستورد كل ملف، يرسم كل إطاراته، ويطلع أي منطقة تتغير لإطار واحد وترجع (تشوه لحظي).

الاستخدام: glitch_scan.py RISHA_BIN FILE...
الرمش السريع والحركة الخاطفة يطلعون بالنتيجة أيضاً، فالنتيجة قائمة للمراجعة بالعين مو حكم.
"""
import glob, os, subprocess, sys, tempfile
from concurrent.futures import ThreadPoolExecutor

import numpy as np
from PIL import Image

B = 12


def blocks(x):
    h, w = x.shape
    h -= h % B
    w -= w % B
    return x[:h, :w].reshape(h // B, B, w // B, B).mean((1, 3))


def scan(a):
    out = []
    for i in range(1, len(a) - 1):
        q = np.minimum(blocks(np.abs(a[i] - a[i - 1])), blocks(np.abs(a[i] - a[i + 1])))
        s = blocks(np.abs(a[i - 1] - a[i + 1]))
        v = q - 3 * s
        k = np.unravel_index(v.argmax(), v.shape)
        if v[k] > 6:
            out.append((i, round(float(q[k]), 1), (int(k[1]) * B, int(k[0]) * B)))
    return sorted(out, key=lambda t: -t[1])


def one(risha, f):
    name = os.path.basename(f)
    with tempfile.TemporaryDirectory() as d:
        doc = f
        if not f.endswith(".risha"):
            doc = os.path.join(d, "x.risha")
            r = subprocess.run([risha, "import", f, doc], capture_output=True, text=True)
            if r.returncode:
                return f"✗ {name}: {r.stderr.strip()[:120]}"
        out = os.path.join(d, "f")
        os.mkdir(out)
        r = subprocess.run([risha, "frames", doc, out, "--scale", "0.15"], capture_output=True, text=True)
        a = [np.asarray(Image.open(p).convert("L")).astype(float) for p in sorted(glob.glob(out + "/*.png"))]
        if r.returncode or not a:
            return f"✗ {name}: {r.stderr.strip()[:120]}"
        s = scan(a)
        return f"{'✓' if not s else '؟'} {name}: {len(a)} إطار، قفزات {len(s)} {s[:5] if s else ''}"


if __name__ == "__main__":
    with ThreadPoolExecutor(4) as ex:
        for line in ex.map(lambda f: one(sys.argv[1], f), sys.argv[2:]):
            print(line, flush=True)
