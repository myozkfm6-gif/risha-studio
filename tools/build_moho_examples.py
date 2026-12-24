#!/usr/bin/env python3
"""
يعيد بناء أمثلة موهو المرفقة بالتطبيق من ملفاتها الأصلية (examples-src/moho) بمستورد ريشة الحالي.
يشتغل تلقائياً ويا كل بناء للتطبيق (مهمة mohoExamples بـ gradle)، فأي إصلاح بالمستورد يوصل للأمثلة بنفس النسخة.
الاستخدام: python3 tools/build_moho_examples.py RISHA_BIN [SRC OUT]
بدون SRC وOUT: الأمثلة العامة. وياهن: مجلد خاص بفهرسه (شخصيات ما ننشرها).
"""
import json, os, shutil, subprocess, sys, tempfile, zipfile
from PIL import Image

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
SRC = os.path.join(ROOT, 'examples-src', 'moho')
EX = os.path.join(ROOT, 'app', 'src', 'main', 'assets', 'examples')
GROUP, CREDIT, LIC = 'شخصيات موهو', 'ملف موهو أصلي أرسله صاحب ريشة', 'من صاحب المشروع'

def recompress(path):
    """نفس المحتوى بضغط أعلى (المثال يصغر حجم التطبيق)."""
    tmp = path + '.z'
    with zipfile.ZipFile(path) as a, zipfile.ZipFile(tmp, 'w', zipfile.ZIP_DEFLATED, compresslevel=9) as b:
        for i in a.infolist():
            zi = zipfile.ZipInfo(i.filename, date_time=(1980, 1, 1, 0, 0, 0)); zi.compress_type = zipfile.ZIP_DEFLATED
            b.writestr(zi, a.read(i.filename))
    os.replace(tmp, path)

def thumb(risha, frame, png, out):
    subprocess.run([risha, 'png', out, png, '--frame', str(frame), '--scale', '0.35'], check=True, capture_output=True)
    im = Image.open(png).convert('RGBA'); bg = Image.new('RGBA', im.size, 'white'); bg.alpha_composite(im); im = bg.convert('RGB')
    im.thumbnail((240, 135)); t = Image.new('RGB', (240, 135), 'white'); t.paste(im, ((240 - im.width) // 2, (135 - im.height) // 2))
    return t

def is_still(risha, path, td):
    """هل المثال بدون حركة؟ (نقارن أول إطار ويا نص وربع وثلث المدة، مثل اختبار المحرك)"""
    info = json.loads(subprocess.run([risha, 'info', path], capture_output=True, text=True, check=True).stdout)
    frames = int(info.get('frames', 1))
    a = os.path.join(td, 'a.png'); subprocess.run([risha, 'png', path, a, '--frame', '0', '--scale', '0.25'], check=True, capture_output=True)
    for k in (4, 3, 2):
        b = os.path.join(td, 'b.png'); subprocess.run([risha, 'png', path, b, '--frame', str(frames // k), '--scale', '0.25'], check=True, capture_output=True)
        if open(a, 'rb').read() != open(b, 'rb').read(): return False
    return True

def main():
    global SRC, EX
    risha = sys.argv[1]
    if len(sys.argv) > 3:
        SRC, EX = os.path.abspath(sys.argv[2]), os.path.abspath(sys.argv[3])
        shutil.rmtree(EX, ignore_errors=True); os.makedirs(os.path.join(EX, 'thumbs'))
        json.dump([], open(os.path.join(EX, 'index.json'), 'w'))
    items = json.load(open(os.path.join(SRC, 'list.json'), encoding='utf-8'))
    idx_p = os.path.join(EX, 'index.json'); idx = json.load(open(idx_p, encoding='utf-8'))
    from concurrent.futures import ThreadPoolExecutor
    mine = {i['file'] for i in items} | {'set_' + i['file'] for i in items}
    for f in mine:
        if os.path.exists(os.path.join(EX, f)): os.remove(os.path.join(EX, f))
    keep = [e for e in idx if e['file'] not in mine]
    added = []
    with tempfile.TemporaryDirectory() as td0:
        def one(ki):
            k, it = ki; td = os.path.join(td0, str(k)); os.makedirs(td)
            out = os.path.join(EX, it['file'])
            r = subprocess.run([risha, 'import', os.path.join(SRC, it['src']), out], capture_output=True, text=True)
            if r.returncode != 0: raise RuntimeError(f"فشل استيراد {it['src']}: {r.stderr[-400:]}")
            recompress(out)
            # الشخصيات الواقفة (بدون حركة) اسمها يبدي بـ set_ مثل باقي الأمثلة الواقفة
            if is_still(risha, out, td) and not it['file'].startswith('set_'):
                nf = 'set_' + it['file']; os.replace(out, os.path.join(EX, nf)); it = dict(it, file=nf); out = os.path.join(EX, nf)
            elif not is_still(risha, out, td) and it['file'].startswith('set_'):
                print('  تنبيه: صار بيه حركة', it['file'])
            thumb(risha, it['frame'], os.path.join(td, 't.png'), out).save(os.path.join(EX, 'thumbs', it['thumb']), optimize=True)
            e = ({'file': it['file'], 'title': it['title'], 'kind': 'rig', 'group': it.get('group', GROUP), 'credit': it.get('credit', CREDIT), 'license': it.get('license', LIC), 'thumb': 'thumbs/' + it['thumb']})
            print('✔', it['file'], os.path.getsize(out) // 1024, 'KB')
            return e
        with ThreadPoolExecutor(3) as ex: added = list(ex.map(one, enumerate(items)))
    # أمثلة موهو أول القائمة
    json.dump(added + keep, open(idx_p, 'w', encoding='utf-8'), ensure_ascii=False, indent=1)
    print('أمثلة موهو:', len(added), '— المجموع:', len(added) + len(keep))

if __name__ == '__main__':
    main()
