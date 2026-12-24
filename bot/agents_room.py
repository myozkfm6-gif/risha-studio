"""غرفة الوكلاء الذكية — أدوات بدون نموذج: فهم الطلب العراقي، ذاكرة كل شخصية، والفحص والتصحيح بالمحرك.

كلشي هنا يشتغل محلياً بمحرك ريشة (أداة risha): ما نرسل المشروع للنموذج، بس بيانات مختصرة.
"""
import json, os, re, threading, time

AR_DIGITS = str.maketrans("٠١٢٣٤٥٦٧٨٩", "0123456789")
NUM_WORDS = [
    ("نص ثانية", 0.5), ("نصف ثانية", 0.5), ("ثانيتين", 2), ("ثانيتان", 2),
    ("عشر", 10), ("تسع", 9), ("ثمان", 8), ("ثمن", 8), ("سبع", 7), ("ست", 6), ("خمس", 5),
    ("اربع", 4), ("أربع", 4), ("ثلاث", 3), ("ثلث", 3), ("اثنين", 2), ("ثنين", 2), ("وحدة", 1), ("واحد", 1),
]
# الحركات: (المعرّف، كلمات تدل عليها، المدة الافتراضية بالثواني)
MOTIONS = [
    ("getup", r"[يت][گق]وم من ال[أا]رض|[گق]ومة من ال[أا]رض|ينهض|تنهض", 2.5),
    ("fall", r"[يت]و[گق]ع|وقوع|[يت]طيح|[يت]سقط", 2.0),
    ("stairs", r"\bدرج\b|الدرج\b|سلّم|سلم ", 3.0),
    ("pickup", r"[يت]لتقط|[يت](?:اخذ|أخذ|شيل)\s.*من ال[أا]رض", 2.5),
    ("sit", r"[يت][گق]عد|قعدة|يجلس|تجلس|جلوس", 2.0),
    ("dance", r"يرقص|ترقص|رقص", 3.0),
    ("run", r"يركض|تركض|ركض|يربع|تربع|يجري|تجري|اركض", 2.0),
    ("jump", r"ينط|تنط|نطّ|نط |يقفز|تقفز|قفز|قفزة", 1.2),
    ("wave", r"يلوّح|يلوح|تلوح|تلوّح|تلويح|يأشر|تأشر|باي باي|يسلم بإيده|تسلم بإيدها", 2.0),
    ("nod", r"يهز راس|تهز راس|هز الراس|هز راس|يهز رأس|تهز رأس|يوافق", 1.5),
    ("tail_wag", r"يهز ذيل|تهز ذيل|ذيله|ذيلها", 2.0),
    ("flap", r"يرفرف|ترفرف|رفرفة|جناح", 2.0),
    ("walk_in_place", r"يمشي بمكان|تمشي بمكان|بمكانه|بمكانها", 3.0),
    ("walk", r"يمشي|تمشي|مشي|امشي|يتمشى|تتمشى|يتمشه|تتمشه", 3.0),
    ("idle", r"واقف|واقفة|يتنفس|تتنفس|ينتظر|تنتظر", 2.0),
]
SEQ_SPLIT = r"\s*(?:،|,|\.|؛)?\s*(?:وبعدين|بعدين|وبعدها|وبعده|بعدها|بعده|ثم|وراها|ومن بعد)\s+"


def _seconds(text):
    t = text.translate(AR_DIGITS)
    m = re.search(r"(\d+(?:\.\d+)?)\s*(?:ثانية|ثواني|ثوان|ثانيه|ث\b|sec|s\b)", t)
    if m:
        return float(m.group(1))
    m = re.search(r"(\d+(?:\.\d+)?)\s*(?:دقيقة|دقايق|دقائق)", t)
    if m:
        return float(m.group(1)) * 60
    for w, v in NUM_WORDS:
        if re.search(w + r"\S*\s*(?:ثانية|ثواني|ثوان|ثانيه)", t) or (w.startswith("ثانيت") and w in t) or (w.startswith("نص") and w in t):
            return float(v)
    return None


def parse_segment(seg):
    """يفهم مقطع واحد من الطلب. يرجع مهمة أو None إذا ما انفهم."""
    s = " " + seg.strip() + " "
    kind = None
    for k, pat, _ in MOTIONS:
        if re.search(pat, s):
            kind = k
            break
    if not kind:
        return None
    sec = _seconds(s) or next(d for k, _, d in MOTIONS if k == kind)
    t = {"do": "preset", "preset": kind, "seconds": max(0.3, min(30.0, sec)), "strength": 1.0, "turn": False,
         "across": False, "from_edge": False, "direction": 0, "ease": "linear"}
    if re.search(r"يمين|لليمين|اليمين", s):
        t["direction"] = 1
    elif re.search(r"يسار|لليسار|اليسار|شمال|للشمال", s):
        t["direction"] = -1
    if re.search(r"من بداية اللوحة|من اول اللوحة|من أول اللوحة|لنهاية اللوحة|لآخر اللوحة|لاخر اللوحة|عبر اللوحة|من طرف لطرف|من الحافة|من حافة|كل اللوحة|من بداية الشاشة|لنهاية الشاشة", s):
        t["across"] = t["from_edge"] = True
    elif re.search(r"لقدام|للأمام|للامام|للإمام", s) and kind in ("walk", "run"):
        t["across"] = True
    slow_fast = re.search(r"(ببط[ءئ]|بطيء|بطيئ|على راحت).{0,25}(تسر|يسر|سريع|تسرّع|يسرّع)", s)
    fast_slow = re.search(r"(سريع|بسرعة).{0,25}(تبط|يبط|توقف بهدوء|بطيء)", s)
    if slow_fast and re.search(r"(تبط|يبط|توقف بهدوء).{0,5}$|وتبط|ويبط", s):
        t["ease"] = "in_out"
    elif slow_fast:
        t["ease"] = "in"
    elif fast_slow or re.search(r"توقف بهدوء|تبطّي بالنهاية|يبطي بالنهاية|تبطئ بالنهاية", s):
        t["ease"] = "out"
    if re.search(r"تستدير|يستدير|تلتف|يلتف|عكس الاتجاه|يرجع لورا|ترجع لورا|يرجع لوره|ترجع لوره", s):
        t["turn"] = True
    if re.search(r"بقوة|بحماس|كلش|هواية", s):
        t["strength"] = 1.3
    elif re.search(r"شوية|خفيف|بهدوء", s):
        t["strength"] = 0.7
    if re.search(r"بسرعة|سريع", s) and kind == "walk" and t["ease"] == "linear":
        t["strength"] = max(t["strength"], 1.15)
    return t


# أفعال وضعيات مو موجودة كحركة جاهزة: الطلب كله يروح للمخرج والنموذج (حتى ما ننفذ نص الطلب وننسى الباقي)
POSE_VERBS = (r"ينام|تنام|نايم|يقعد|تقعد|يجلس|تجلس|ياكل|تاكل|يرقص|ترقص|يضحك|تضحك|يبكي|تبكي|يطير|تطير|يسبح|تسبح|يوقع|توقع|"
              r"يرفع|ترفع|يأشر|تأشر|يأشّر|يحضن|تحضن|يبوس|تبوس|يصفق|تصفق|ينحني|تنحني|يركع|ينبطح|يتمدد|تتمدد|يمد|تمد|يمسك|تمسك|يدور|تدور|يلف|تلف")


def parse_intent(request):
    """يحول الطلب العراقي لخطة مهام بالترتيب، بدون نموذج. يرجع None إذا جزء من الطلب ما انفهم (فيروح للمخرج)."""
    text = (request or "").strip()
    if not text or re.search(POSE_VERBS, text):
        return None
    raw = [x for x in re.split(SEQ_SPLIT, text) if x.strip()]
    # مقطع بلا حركة («ببطء ثم تسرّع») يرجع يلتصق بالي قبله، مو حركة جديدة
    # بس كلمات السرعة تلتصق؛ أي فعل ثاني ما نعرفه («ينام») = الطلب يروح للمخرج والنموذج، ما ننساه
    segs = []
    for x in raw:
        has = any(re.search(pat, " " + x + " ") for _, pat, _ in MOTIONS)
        if segs and not has:
            if not re.search(r"تسر|يسر|تبط|يبط|بهدوء|بسرعة|ببط|على راحت", x):
                return None
            segs[-1] += " ثم " + x
        else:
            segs.append(x)
    tasks, t0 = [], 0.0
    for seg in segs:
        task = parse_segment(seg)
        if not task:
            return None
        task.update(id=f"t{len(tasks) + 1}", start=round(t0, 2), end=round(t0 + task["seconds"], 2))
        t0 += task["seconds"]
        tasks.append(task)
    if not tasks:
        return None
    return {
        "tasks": tasks,
        "three_quarter": bool(re.search(r"ثلاث[ةه]? ?أرباع|ثلاث[ةه]? ?ارباع|3/4|ثلث ارباع|ثلاثة ارباع", text)),
        "physics": bool(re.search(r"فيزياء|شعر[هاه]? يتحرك|الشعر|ذيل[هاه]? يتحرك|ملابس|العباية|تتطاير", text)),
        "character": (re.search(r"(?:خلي|خل)\s+(\S+)", text).group(1) if re.search(r"(?:خلي|خل)\s+(\S+)", text) else ""),
    }


# ───────────────────────── ذاكرة كل شخصية ─────────────────────────
_mem_lock = threading.Lock()


def memory_path(data_dir, signature):
    return os.path.join(data_dir, "memory", f"{signature}.json")


def load_memory(data_dir, signature):
    try:
        with open(memory_path(data_dir, signature)) as f:
            return json.load(f)
    except Exception:
        return None


def save_memory(data_dir, signature, mem):
    os.makedirs(os.path.join(data_dir, "memory"), exist_ok=True)
    p = memory_path(data_dir, signature)
    with _mem_lock:
        tmp = p + ".tmp"
        with open(tmp, "w") as f:
            json.dump(mem, f, ensure_ascii=False)
        os.replace(tmp, p)


def compact_profile(p):
    """ملخص قصير للشخصية (هذا الي ينحفظ بالذاكرة وينرسل للنموذج، مو المشروع كله)."""
    ch = (p.get("characters") or [{}])[0]
    return {
        "signature": p.get("signature"),
        "kind": ch.get("kind"), "parts": ch.get("parts"), "size": ch.get("size"), "leg_length": ch.get("leg_length"),
        "bones": p.get("bone_count"), "usable_bones": p.get("usable_bones"), "layers": p.get("layers"),
        "bound_layers": p.get("bound_layers"), "facing": p.get("facing"), "three_quarter": p.get("three_quarter"),
        "turn_controls": p.get("turn_controls") or [], "ik_chains": p.get("ik_chains"), "smart_bones": len(p.get("smart_bones") or []),
        "switches": len(p.get("switches") or []), "physics": p.get("physics"), "ready": p.get("ready"), "needs_rig": p.get("needs_rig"),
        "issues": (p.get("issues") or [])[:8],
        "roles": {b["name"]: b["role"] for b in p.get("bones", []) if b.get("role")},
    }


def remember(data_dir, profile, record):
    """يضيف حركة للذاكرة: الطلب، النتيجة، الفحوصات الفاشلة، والتصحيح الي نجح."""
    sig = profile.get("signature") or "unknown"
    mem = load_memory(data_dir, sig) or {"profile": compact_profile(profile), "history": [], "fixes": {}}
    mem["profile"] = compact_profile(profile)
    mem["history"] = (mem.get("history") or [])[-29:] + [dict(record, at=int(time.time()))]
    for fx in record.get("fixes_worked") or []:
        mem.setdefault("fixes", {})[fx["check"]] = fx["fix"]
    save_memory(data_dir, sig, mem)
    return mem


# ───────────────────────── الفحص والتصحيح ─────────────────────────
CHECK_AR = {"moved": "تحرك", "bones": "العظام المطلوبة", "direction": "الاتجاه", "reach": "الوصول للحافة", "inside": "داخل اللوحة",
            "visible": "ظاهرة", "deform": "بدون تشوه", "limbs": "زوايا الرجلين", "ground": "القدم على الأرض", "slip": "بدون انزلاق",
            "timing": "التوقيت", "layers": "ترتيب الطبقات", "feet": "عظام الرجلين"}


def expectation(task, fps):
    a = round(task["start"] * fps)
    b = max(a + 1, round(task["end"] * fps) - 1)
    moving = task["preset"] in ("walk", "run")
    return {"from": a, "to": b, "travel": float(task.get("direction") or 0) if moving else 0.0,
            "reach_edge": bool(task.get("from_edge")), "gait": task["preset"] in ("walk", "walk_in_place"),
            "seconds": task["seconds"], "samples": 9}


def correction_for(task, failed, fixes_memory):
    """من الفحوصات الفاشلة: تصحيح حقيقي لمعاملات الحركة (مو كلام)."""
    t = dict(task)
    done = []
    for c in failed:
        cid = c["id"]
        if cid in fixes_memory and fixes_memory[cid].get("set"):
            t.update(fixes_memory[cid]["set"]); done.append({"check": cid, "fix": fixes_memory[cid]})
            continue
        if cid == "reach":
            t["across"] = t["from_edge"] = True; done.append({"check": cid, "fix": {"set": {"across": True, "from_edge": True}, "why": "يبدي من الحافة"}})
        elif cid == "inside" and t["preset"] in ("walk", "run") and not t.get("across"):
            t["across"] = True; done.append({"check": cid, "fix": {"set": {"across": True}, "why": "مسار المشي ينحسب داخل حدود اللوحة"}})
        elif cid == "inside":
            t["strength"] = round(max(0.5, t.get("strength", 1) * 0.8), 2); done.append({"check": cid, "fix": {"set": {"strength": t["strength"]}, "why": "حركة أهدأ حتى تبقى داخل اللوحة"}})
        elif cid in ("slip", "ground"):
            t["ease"] = "linear"; t["strength"] = 1.0; done.append({"check": cid, "fix": {"set": {"ease": "linear", "strength": 1.0}, "why": "سرعة ثابتة حتى القدم تثبت"}})
        elif cid == "moved":
            t["strength"] = round(min(1.8, t.get("strength", 1) * 1.4), 2); done.append({"check": cid, "fix": {"set": {"strength": t["strength"]}, "why": "حركة أقوى"}})
        elif cid == "limbs" or cid == "deform":
            t["strength"] = round(max(0.5, t.get("strength", 1) * 0.75), 2); done.append({"check": cid, "fix": {"set": {"strength": t["strength"]}, "why": "تأرجح أقل حتى ما تنثني الرجل"}})
    return t, done
