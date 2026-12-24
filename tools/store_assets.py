#!/usr/bin/env python3
"""ينسخ أصول التطبيق لنسخة السوق: يخلي بس الأمثلة الي رخصتها مفتوحة وتسمح بالنشر.

الاستخدام: store_assets.py ASSETS OUT
الي رخصته مو بالقائمة ينشال ملفه وصورته، ويفشل البناء إذا بقى ملف مثال مو مذكور بالفهرس.
"""
import json, os, shutil, sys

OPEN = {"MIT", "Unlicense", "CC0", "CC0-1.0", "Apache-2.0", "CC-BY-4.0"}


def main(src, out):
    shutil.rmtree(out, ignore_errors=True)
    shutil.copytree(src, out)
    ex = os.path.join(out, "examples")
    index = json.load(open(os.path.join(ex, "index.json"), encoding="utf-8"))
    keep = [e for e in index if e.get("license") in OPEN]
    drop = [e for e in index if e not in keep]
    for e in drop:
        stem = e["file"].rsplit(".", 1)[0]
        for path in (e["file"], e.get("thumb") or "", f"thumbs/{stem}.png", f"thumbs/{stem.removeprefix('set_')}.png"):
            p = os.path.join(ex, path)
            if path and os.path.isfile(p):
                os.remove(p)
    json.dump(keep, open(os.path.join(ex, "index.json"), "w", encoding="utf-8"), ensure_ascii=False)
    files = {f for f in os.listdir(ex) if f.endswith(".risha")}
    if files != {e["file"] for e in keep}:
        sys.exit(f"أمثلة غير متطابقة ويا الفهرس: {sorted(files ^ {e['file'] for e in keep})}")
    if not keep:
        sys.exit("ماكو ولا مثال برخصة مفتوحة")
    print(f"نسخة السوق: بقى {len(keep)} مثال، وانشال {len(drop)}")


if __name__ == "__main__":
    main(*sys.argv[1:3])
