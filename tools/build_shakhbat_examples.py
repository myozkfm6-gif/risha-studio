#!/usr/bin/env python3
"""يبني كل أمثلة شخبط (شخصيات وأماكن) داخل assets/examples ويحدّث catalog_sources.json و index.json.
الاستخدام: build_shakhbat_examples.py CHAR_DUMP_DIR SET_DUMP_DIR"""
import json, os, sys, glob
here = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, here)
from import_shakhbat import convert_char, convert_set, K
CH, ST = sys.argv[1:3]
EX = os.path.join(here, '..', 'app', 'src', 'main', 'assets', 'examples')
src = json.load(open(os.path.join(here, 'catalog_sources.json'), encoding='utf-8'))
idx = json.load(open(os.path.join(EX, 'index.json'), encoding='utf-8'))
HUMAN_BG = 380.0  # طول الإنسان بالبكسل على المكان
HUMAN = 258.0  # طول الإنسان بوحدات شخبط بالمكان
ANIMS = [("idle", "يقف", "تقف", False), ("walk", "يمشي", "تمشي", True), ("talk", "يحكي", "تحكي", False), ("dance", "يرقص", "ترقص", False),
         ("jump", "يقفز", "تقفز", False), ("wave", "يلوّح", "تلوّح", False), ("sad", "حزين", "حزينة", False), ("angry", "زعلان", "زعلانة", False),
         ("laugh", "يضحك", "تضحك", False), ("sit", "يقعد", "تقعد", False), ("surprise", "متفاجئ", "متفاجئة", False), ("sleep", "ينام", "تنام", False)]
SETS = {"street": "بالشارع", "park": "بالحديقة", "beach": "على البحر", "market": "بالسوق", "school": "بالمدرسة", "cafe": "قدام المقهى", "room": "بالغرفة", "hills": "بالتلال"}
SKY = {"day": "", "dawn": " وقت الفجر", "sunset": " وقت الغروب", "night": " بالليل"}
meas = {}
idx = [e for e in idx if not e['file'].startswith(('sh_', 'set_'))]
for f in sorted(glob.glob(os.path.join(CH, '*.json'))):
    d = json.load(open(f, encoding='utf-8'))
    key = 'sh_' + d['id']
    m = convert_char(f, os.path.join(EX, key + '.risha'))
    meas[key] = m
    fem = d['name'].endswith(('ة', 'ه', 'اء', 'ى')) or d['id'] in ('luz', 'banafsaj', 'nijma', 'shamsa', 'qamar_ahmar', 'warda', 'zarqa', 'lulu', 'sukkara', 'zaytoona', 'rumana', 'baydha')
    src['characters'][key] = dict(file=key + '.risha', name=d['name'], g='f' if fem else 'm', drop=['shadow·'] if False else [], kind='shakhbat',
                                  size=round(m['height'] / K / HUMAN, 4), rotate=True, anims=[[a, vm, vf, ac, 1] for a, vm, vf, ac in ANIMS])
    idx.append(dict(file=key + '.risha', title=f"{d['name']} — 12 حركة بالعظام", kind='rig', credit='شخبط — شخصية أصلية متجهية', license='خاص بالمشروع', thumb=''))
    print(key, m, flush=True)
n = 0
for sid, sname in SETS.items():
    for si, sky in enumerate(SKY):
        if sid == 'room' and sky in ('dawn', 'sunset'):
            continue
        seed = 7 if si % 2 == 0 else 19
        key = f'set_{sid}_{sky}'
        title = f"{sname}{SKY[sky]}".strip()
        r = convert_set(os.path.join(ST, f'set_{sid}_{seed}.json'), sky, os.path.join(EX, key + '.risha'), title)
        src['backgrounds'][key] = dict(file=key + '.risha', name=title, keep=['bg-'], front=['fg-'], ground=r['ground'], human_h=HUMAN_BG)
        idx.append(dict(file=key + '.risha', title=f"مكان: {title}", kind='scene', credit='شخبط — مكان أصلي متجهي', license='خاص بالمشروع', thumb=''))
        n += 1
print('sets', n)
json.dump(src, open(os.path.join(here, 'catalog_sources.json'), 'w', encoding='utf-8'), ensure_ascii=False, indent=1)
json.dump(idx, open(os.path.join(EX, 'index.json'), 'w', encoding='utf-8'), ensure_ascii=False, indent=1)
old = json.load(open(os.path.join(here, 'measure.json'))) if os.path.exists(os.path.join(here, 'measure.json')) else {}
old.update(meas)
json.dump(old, open(os.path.join(here, 'measure.json'), 'w'), ensure_ascii=False, indent=1)
