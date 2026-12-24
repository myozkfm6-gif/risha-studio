#!/usr/bin/env python3
"""فريق وكلاء ريشة — يشتغل على السيرفر، ويحرّك مشاريع ‎.risha‎ بمحرك ريشة نفسه (أداة risha).

الفريق (كل واحد دوره حقيقي، والنموذج ما يلمس الملف مباشرة؛ يختار أوامر من قائمة محددة والمحرك ينفذها):
  المخرج       — نموذج ذكاء اصطناعي: يفهم الطلب العربي ويطلع خطة حركات بالثواني.
  خبير العظام  — يفحص الشخصية بالمحرك (analyze_character) ويبني الهيكل تلقائياً إذا ماكو عظام.
  المحرّك       — ينفذ الخطة بأوامر المحرك (set_doc, apply_preset) ويحفظ.
  الناقد        — يرسم إطارات بالمحرك ويقيس الحركة فعلاً، والنموذج يقرر: مقبول لو يعيد بقوة ثانية (مرة وحدة).

المفاتيح تنقرى من متغيرات البيئة فقط: RISHA_LLM_KEY / RISHA_LLM_BASE / RISHA_LLM_MODEL.
خادم HTTP داخلي (127.0.0.1:8097) للتطبيق عبر بوابة السيرفر ‎/risha/‎، والتطبيق يرتبط برمز من البوت (/app).
لا يحتاج مكتبات خارجية.
"""
import base64, hashlib, json, os, re, secrets, shutil, subprocess, sys, tempfile, threading, time, urllib.request, uuid
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import agents_room as room
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

ROOT = os.path.dirname(os.path.abspath(__file__))
ENGINE = os.environ.get("RISHA_ENGINE", os.path.join(ROOT, "risha"))
DATA = os.environ.get("RISHA_AGENTS_DATA", os.path.join(ROOT, "agents"))
PORT = int(os.environ.get("RISHA_AGENTS_PORT", "8097"))
MAX_PROJECT = 40 * 1024 * 1024
MAX_SECONDS = 30
_lock = threading.Lock()

AGENTS = {
    "director": "المخرج",
    "rigger": "خبير العظام",
    "animator": "المحرّك",
    "critic": "الناقد",
    "coordinator": "المنسّق",
    "workers": "عمّال الوضعيات",
    "reviewer": "المراجع",
    "analyst": "محلل الشخصية",
    "planner": "مخطط الحركة",
    "physics": "خبير الفيزياء",
    "corrector": "المصحّح",
}
PRESETS = {
    "walk": "مشي للأمام", "run": "ركض", "walk_in_place": "مشي بمكانه", "jump": "قفز", "wave": "تلويح",
    "idle": "وقوف وتنفّس", "nod": "هز الرأس", "tail_wag": "هز الذيل", "flap": "رفرفة الأجنحة", "bounce": "نطّ كرتوني",
    "sit": "قعدة", "stairs": "صعود درج", "pickup": "ياخذ غرض من الأرض", "dance": "رقص", "fall": "وقوع", "getup": "گومة من الأرض",
}


class TeamError(Exception):
    pass


# ───────────────────────── النموذج ─────────────────────────
def llm_config():
    return (os.environ.get("RISHA_LLM_BASE", "").strip().rstrip("/"),
            os.environ.get("RISHA_LLM_MODEL", "").strip(),
            os.environ.get("RISHA_LLM_KEY", "").strip())


FALLBACK_MODELS = ["openai/gpt-oss-120b", "qwen/qwen3.8-27b", "openai/gpt-oss-20b"]
_model_override = {}


def _available_models(base, key):
    try:
        req = urllib.request.Request(base.rstrip("/") + "/models", headers={"Authorization": "Bearer " + key, "User-Agent": "RishaStudio/1.0 (agents)"})
        with urllib.request.urlopen(req, timeout=30) as r:
            return [m.get("id") for m in json.loads(r.read()).get("data", [])]
    except Exception:
        return []


def _chat_real(system, user, max_tokens=700):
    base, model, key = llm_config()
    model = _model_override.get(model, model)
    try:
        return _chat_once(base, model, key, system, user, max_tokens)
    except TeamError as e:
        if "model_not_found" not in str(e) and "does not exist" not in str(e):
            raise
        # النموذج المضبوط انسحب من المزود: نختار بديل متوفر فعلاً عنده ونكمل
        have = _available_models(base, key)
        alt = next((m for m in FALLBACK_MODELS if m in have), None)
        if not alt:
            raise
        log_note(f"model {model} unavailable, using {alt}")
        _model_override[llm_config()[1]] = alt
        return _chat_once(base, alt, key, system, user, max_tokens)


def log_note(msg):
    print("[agents]", msg, file=sys.stderr, flush=True)


def _chat_once(base, model, key, system, user, max_tokens):
    if not (base and model and key):
        raise TeamError("نموذج الوكلاء مو مضبوط على السيرفر (RISHA_LLM_*)")
    if base.endswith("/chat/completions"):
        urls = [base]
    else:
        urls = [base + "/chat/completions", base + "/v1/chat/completions"] if not base.endswith("/v1") else [base + "/chat/completions"]
    payload = {"model": model, "temperature": 0.3, "max_tokens": max_tokens,
               "messages": [{"role": "system", "content": system}, {"role": "user", "content": user}]}
    if "gpt-oss" in model or "qwen3" in model:
        payload["max_tokens"] = max_tokens + 1500           # نماذج تفكر: التفكير ياكل من نفس الحد
        if "gpt-oss" in model:
            payload["reasoning_effort"] = "low"
    body = json.dumps(payload).encode()
    last = None
    for url in urls:
        req = urllib.request.Request(url, body, {"Content-Type": "application/json", "Authorization": "Bearer " + key,
                                                 "User-Agent": "RishaStudio/1.0 (agents)"})
        for attempt in range(3):
            try:
                with urllib.request.urlopen(req, timeout=max(5, min(40, remaining() - 2))) as r:
                    out = json.loads(r.read())
                return out["choices"][0]["message"]["content"] or ""
            except urllib.error.HTTPError as e:
                last = f"HTTP {e.code}"
                detail = e.read()[:200].decode("utf-8", "replace")
                if e.code == 404:
                    last += " " + detail.replace(key, "***")
                    break   # نجرب الشكل الثاني للعنوان
                if e.code not in (429, 500, 502, 503, 504):
                    raise TeamError(f"النموذج رفض الطلب ({last})")
            except Exception as e:
                last = type(e).__name__
            if remaining() < 8:
                break
            time.sleep(1 + attempt * 2)
    raise TeamError(f"النموذج ما رد ({last})")


chat = _chat_real   # الاختبارات تبدّله بنموذج تجريبي معلَن


def ask_json(system, user, max_tokens=700):
    """يطلب JSON من النموذج ويستخرجه حتى لو كتب نص حوله."""
    for _ in range(2):
        t = chat(system, user, max_tokens)
        a, b = t.find("{"), t.rfind("}")
        if a >= 0 and b > a:
            try:
                return json.loads(t[a:b + 1])
            except json.JSONDecodeError:
                pass
        user += "\n\nرجّع JSON صالح فقط بدون أي نص ثاني."
    raise TeamError("رد النموذج مو JSON صالح")


# ───────────────────────── المحرك ─────────────────────────
def engine(*args, timeout=300):
    r = subprocess.run([ENGINE, *[str(a) for a in args]], capture_output=True, text=True, timeout=timeout)
    if r.returncode != 0:
        raise TeamError((r.stderr or r.stdout).strip()[:300] or "خطأ بالمحرك")
    return r.stdout


def query(path, method, args=None):
    return json.loads(engine("query", path, method, json.dumps(args or {})))


def run_steps(path, steps, out):
    sp = out + ".steps.json"
    with open(sp, "w") as f:
        json.dump(steps, f, ensure_ascii=False)
    try:
        return engine("run", path, sp, out)
    finally:
        os.remove(sp)


# ───────────────────────── الفريق ─────────────────────────
# طريقة شغل الفريق مأخوذة من «السرب» بمشروع JCode (MIT): منسّق يقسم الشغل لمهام مرتبة، عمّال يشتغلون بالتوازي،
# ومراجع يفحص كل مهمة بقياس حقيقي قبل الحكم. هنا العمّال يكتبون وضعيات وحركات بمحرك ريشة، مو كود.
TIME_BUDGET = float(os.environ.get("RISHA_TEAM_BUDGET", "55"))   # كل طلب يخلص قبل دقيقة
_ctx = threading.local()


def remaining():
    d = getattr(_ctx, "deadline", None)
    return 1e9 if d is None else d - time.time()


POSE_GUIDE = """دليل الوضعيات (تدريب): الزاوية rot بالدرجات نسبةً لوضع الرسم الأصلي، والموجب = مع عقارب الساعة على الشاشة.
- ينام/يتمدد على جنبه: root rot ±85 (الإشارة حسب جهة الرأس: الرأس لازم يروح لجهة المساحة)، head rot 10، tail rot 20. المحرك يثبته على الأرض تلقائياً.
- ينام على ظهره: root rot 180 مو مستحسن؛ استخدم ±90 مع arm/leg rot -40.
- يكعد/يگعد: root dy +25 (ينزل)، leg_l و leg_r rot ±70 (الرجلين للكدام)، shin rot ∓70، body rot 5.
- يباوع فوك: head rot -25 (إذا يباوع يمين) أو +25 (إذا يسار). يباوع جوه: العكس.
- يرفع إيده: arm_r rot -150، forearm_r rot -20. يرفع الإيدين ثنينهن: arm_l و arm_r -150.
- خايف/منكمش: root sy 0.9، head rot 10، arm_l/arm_r rot -60، tail rot 40.
- ينحني/يسلّم: body rot 35، head rot 20 (أو بالسالب إذا يباوع يسار).
- فرحان/يحتفل: arm_l و arm_r rot -160، root dy -10، back=true للحركات الي ترجع.
- حزين: head rot 20، arm rot 10، body sy 0.95، tail rot 30.
- يتمطّى: arm_l/arm_r rot -170، body sy 1.08.
الأسماء المسموحة للعظام: أسماء الأدوار (root, body, chest, neck, head, arm_l, arm_r, forearm_l, forearm_r, leg_l, leg_r, shin_l, shin_r,
front_leg_l, front_leg_r, back_leg_l, back_leg_r, tail, ear, hair, wing_l, wing_r) أو اسم العظمة نفسه من القائمة."""

DIRECTOR_SYS = """إنت «المخرج» بفريق استوديو ريشة للتحريك. تفهم طلب المستخدم (عربي/عراقي) مهما جان خيالي، وتقسمه لمقاطع متسلسلة بالوقت.
كل مقطع جملة قصيرة واضحة شنو يصير وكم ثانية (إذا المستخدم ما حدد: حركة 2 ثانية، وضعية 1 ثانية، ثبات 1.5 ثانية).
لا تحذف أي جزء من الطلب ولا تضيف أشياء ما طلبها. المجموع ما يتجاوز 30 ثانية.
رجّع JSON فقط: {"say": "جملة للفريق بالعراقي", "beats": ["يمشي 3 ثواني", "يهز راسه 2 ثانية", ...]}
إذا الطلب مو تحريك (مثلاً ارسم بيت) رجّع beats فارغة وبـsay وضّح."""

COORD_SYS = """إنت «المنسّق» (طريقة سرب JCode) بفريق ريشة. توصلك مقاطع المخرج، وتحولها لمهام منفذة بالترتيب.
أنواع المهام:
1) preset: حركة جاهزة متكررة. الأسماء: """ + "، ".join(f"{k}={v}" for k, v in PRESETS.items()) + """.
   حقول: preset, seconds, turn (true إذا يستدير ويرجع عكس اتجاهه)، across (true إذا يعبر اللوحة كلها)، strength 0.3-2.
2) pose: أي وضعية أو إيماءة ما موجودة جاهزة (ينام، يكعد، يباوع فوك، يرفع إيده، يتمطّى، يوقع، ينحني...). حقول: seconds، desc (وصف دقيق للوضعية)،
   back (true إذا يرجع لوضعه بنفس المدة، مثل إيماءة سريعة؛ false إذا يبقى بالوضعية). اكتب desc بالعربي.
3) hold: يبقى على حاله. حقل: seconds.
إذا انذكرت «شخصيات المشهد» بالرسالة، ضيف لكل preset وpose حقل who برقم الشخصية المقصودة (حسب اسمها أو أدوارها: back_leg = حيوان، arm = إنسان).
رتّب المهام مثل المقاطع بالضبط. إذا وضعية لازم تبقى مدة (مثلاً ينام وبعده يبقى نايم) سوّها pose ثم hold.
رجّع JSON فقط: {"tasks": [{"do":"preset","preset":"walk","seconds":3,"turn":false,"across":false,"strength":1}, {"do":"pose","seconds":1,"desc":"...","back":false}, {"do":"hold","seconds":2}]}"""

WORKER_SYS = """إنت «عامل وضعيات» (عامل بسرب JCode) بفريق ريشة. تحول وصف وضعية لزوايا عظام لشخصية ثنائية الأبعاد.
""" + POSE_GUIDE + """
رجّع JSON فقط: {"bones": [{"bone": "head", "rot": 20}, {"bone": "root", "rot": -85, "dy": 0}, {"bone":"body","sy":1.05}]}
الحقول الممكنة لكل عظمة: rot (درجات، بين -180 و180)، dx و dy (بكسل)، sx و sy (مقياس 0.3-2). استخدم بس العظام الموجودة."""

CRITIC_SYS = """إنت «الناقد» (الحَكَم) بفريق ريشة. يوصلك تقرير «المراجع»: قياسات حقيقية من المحرك لكل مهمة
(motion = نسبة البكسلات الي تغيرت، motion_rel = نفس الشي نسبةً لحجم الشخصية (أقل من 0.02 يعني ما بانت)، dx = انتقال المركز أفقياً كنسبة من عرض اللوحة وإشارته الاتجاه، outside = الشخصية طالعة برا اللوحة، empty = ما تبين)
وملاحظات المراجع. قرر إذا النتيجة تلبي الطلب، وإذا لا حدد التصليح لكل مهمة.
رجّع JSON فقط: {"ok": true/false, "say": "رأيك بجملة أو جملتين بالعراقي",
 "fixes": [{"id": "t2", "strength_factor": 1.5}, {"id": "t4", "redo": "وصف أوضح للوضعية"}]}"""


def _num(v, lo, hi, d):
    try:
        x = float(v)
        return d if x != x else max(lo, min(hi, x))
    except (TypeError, ValueError):
        return d


def pick_who(v, chars):
    """رقم شخصية موجودة بالمشهد فعلاً، وإلا بدون تحديد."""
    try:
        n = int(v)
    except (TypeError, ValueError):
        return None
    return str(n) if any(c["index"] == n for c in chars) else None


def plan_tasks(raw, presets_ok, chars=()):
    """يتحقق من مهام المنسّق: يرفض الحركات الغير موجودة، يحد الأوقات، ويحسب البداية والنهاية بالتسلسل."""
    tasks, t = [], 0.0
    for r in raw or []:
        kind = str(r.get("do", "")).strip()
        sec = _num(r.get("seconds"), 0.3, 15, 1.5)
        if kind == "preset":
            pid = str(r.get("preset", ""))
            if pid not in presets_ok:
                continue
            task = {"do": "preset", "preset": pid, "turn": bool(r.get("turn")), "across": bool(r.get("across")),
                    "strength": _num(r.get("strength"), 0.3, 2, 1)}
        elif kind == "pose":
            desc = str(r.get("desc", "")).strip()[:200]
            if not desc:
                continue
            task = {"do": "pose", "desc": desc, "back": bool(r.get("back"))}
        elif kind == "hold":
            task = {"do": "hold"}
        else:
            continue
        if t + sec > MAX_SECONDS:
            sec = MAX_SECONDS - t
        if sec < 0.3:
            break
        who = pick_who(r.get("who"), chars)
        if who and kind != "hold":
            task["who"] = who
        task.update(id=f"t{len(tasks) + 1}", seconds=round(sec, 2), start=round(t, 2), end=round(t + sec, 2))
        tasks.append(task)
        t += sec
    return tasks


def task_label(t):
    if t["do"] == "preset":
        return PRESETS[t["preset"]] + (" (يستدير)" if t["turn"] else "") + (" عبر اللوحة" if t["across"] else "")
    if t["do"] == "pose":
        return "وضعية: " + t["desc"] + (" ويرجع" if t["back"] else "")
    return "يبقى على حاله"


def pose_worker(task, roles, facing, hint=""):
    user = (f"الوضعية المطلوبة: {task['desc']}" + (f"\nملاحظة الناقد: {hint}" if hint else "") +
            f"\nالشخصية مرسومة تباوع {'يمين' if facing > 0 else 'يسار'} (إذا استدارت المحرك يعكس الوضعية تلقائياً، فاحسب الزوايا على رسمتها الأصلية).\nالعظام (الاسم: الدور): " +
            ", ".join(f"{r['name']}: {r['role'] or '-'}" for r in roles[:60]))
    p = ask_json(WORKER_SYS, user, 500)
    names = {r["name"].lower() for r in roles} | {r["role"] for r in roles if r["role"]}
    names |= {g for g in ("tail", "wing_l", "wing_r") if any(r["role"].startswith(g) for r in roles)}
    bones = []
    for b in p.get("bones") or []:
        n = str(b.get("bone", "")).strip()
        if n.lower() not in names:
            continue
        e = {"bone": n}
        for k, lo, hi in (("rot", -180, 180), ("dx", -400, 400), ("dy", -400, 400), ("sx", 0.3, 2), ("sy", 0.3, 2)):
            if b.get(k) is not None:
                e[k] = round(_num(b[k], lo, hi, 0 if k in ("rot", "dx", "dy") else 1), 3)
        if len(e) > 1:
            bones.append(e)
    return bones


def build_task_steps(fps, tasks, poses, factors):
    total = max(1, round(tasks[-1]["end"] * fps))
    steps = [{"m": "exec", "a": {"op": "set_doc", "frames": total}}, {"m": "clear_bone_tracks", "a": {}}]
    for t in tasks:
        a, b = round(t["start"] * fps), min(total - 1, round(t["end"] * fps) - 1)
        if b <= a:
            continue
        f = factors.get(t["id"], 1.0)
        if t["do"] == "preset":
            pa = {"name": t["preset"], "from": a, "to": b, "turn": t["turn"],
                  "across": t["across"], "strength": round(max(0.3, min(2, t["strength"] * f)), 3)}
            for k in ("direction", "from_edge", "ease"):
                if t.get(k) not in (None, "", 0, False):
                    pa[k] = t[k]
            if t.get("who"):
                pa["who"] = t["who"]
            steps.append({"m": "apply_preset", "a": pa})
        elif t["do"] == "pose" and poses.get(t["id"]):
            bones = [dict(x, **({"rot": round(x["rot"] * f, 2)} if "rot" in x else {})) for x in poses[t["id"]]]
            steps.append({"m": "pose_to", "a": dict({"from": a, "to": b, "bones": bones, "back": t["back"]}, **({"who": t["who"]} if t.get("who") else {}))})
    return steps, total


_wcache = {}


def info_wh(path):
    if path not in _wcache:
        _wcache.clear()
        i = json.loads(engine("info", path))
        _wcache[path] = (float(i["width"]), float(i["height"]))
    return _wcache[path]


def review(path, tasks, fps, total):
    """«المراجع»: يرسم بداية ونص ونهاية كل مهمة بالمحرك (بالتوازي) ويقيس فعلاً. بدون نموذج."""
    from concurrent.futures import ThreadPoolExecutor
    try:
        from PIL import Image, ImageChops
    except ImportError:
        return {t["id"]: {"motion": None} for t in tasks}, []
    tmp = tempfile.mkdtemp(prefix="risha-rev-")
    try:
        want = {}
        for t in tasks:
            a, b = round(t["start"] * fps), min(total - 1, round(t["end"] * fps) - 1)
            want[t["id"]] = [a, (a + b) // 2, b]
        frames = sorted({f for v in want.values() for f in v})

        def rend(f):
            p = os.path.join(tmp, f"{f}.png")
            engine("png", path, p, "--frame", f, "--scale", 0.35)
            return f, Image.open(p).convert("L")
        with ThreadPoolExecutor(6) as ex:
            ims = dict(ex.map(rend, frames))
        bounds = dict(zip(frames, query(path, "char_bounds", {"frames": frames})))

        def diff(a, b):
            d = ImageChops.difference(a, b).point(lambda v: 255 if v > 24 else 0)
            return d.histogram()[255] / (a.width * a.height)
        rep, notes = {}, []
        b0 = bounds.get(frames[0])
        base_over = 0.0 if not b0 else max(0.0, -b0[0], b0[2] - info_wh(path)[0], -b0[1], b0[3] - info_wh(path)[1])
        for t in tasks:
            fa, fm, fb = want[t["id"]]
            a, m, b = ims[fa], ims[fm], ims[fb]
            bs = [bounds.get(f) for f in (fa, fm, fb)]
            W, H = info_wh(path)
            ba, bb = bs[0], bs[2]
            dx = 0.0 if not (ba and bb) else ((bb[0] + bb[2]) - (ba[0] + ba[2])) / 2 / W
            # الحركة نسبةً لحجم الشخصية (شخصية صغيرة تحرك إيدها = نسبة بكسلات صغيرة باللوحة)
            area = max(0.002, ((ba[2] - ba[0]) * (ba[3] - ba[1]) / (W * H)) if ba else 0.05)
            mot = max(diff(a, m), diff(m, b), diff(a, b))

            def over(x):
                return 0.0 if not x else max(0.0, -x[0], x[2] - W, -x[1], x[3] - H)
            r = {"motion": round(mot, 4), "motion_rel": round(mot / area, 3), "dx": round(dx, 3),
                 "outside": any(over(x) > base_over + 6 for x in bs),
                 "empty": sum(1 for x in bs if not x)}
            ok = r["empty"] == 0
            if t["do"] == "preset" and t["preset"] in ("walk", "run"):
                if abs(dx) < 0.02:
                    ok = False; notes.append(f"{t['id']}: المفروض يمشي بس ما انتقل")
            elif t["do"] in ("preset", "pose") and r["motion_rel"] < 0.02:
                ok = False; notes.append(f"{t['id']}: الحركة ما بانت")
            if r["outside"]:
                notes.append(f"{t['id']}: جزء من الشخصية طالع برا اللوحة")
            r["ok"] = ok
            rep[t["id"]] = r
        return rep, notes
    finally:
        shutil.rmtree(tmp, ignore_errors=True)


class Control:
    """إيقاف مؤقت / إكمال / إلغاء المهمة من التطبيق. الوكلاء يفحصونه بين كل مرحلة."""
    def __init__(self):
        self.pause = threading.Event()
        self.cancel = threading.Event()
        self.stage = ""
        self.on_stage = None

    def checkpoint(self, stage=None):
        if stage:
            self.stage = stage
            if self.on_stage:
                self.on_stage(stage)
        waited = 0.0
        while self.pause.is_set() and not self.cancel.is_set():
            time.sleep(0.2)
            waited += 0.2
        if waited and getattr(_ctx, "deadline", None):
            _ctx.deadline += waited     # وقت الإيقاف ما ينحسب من الدقيقة
        if self.cancel.is_set():
            raise TeamError("انلغت المهمة؛ المشروع الأصلي ما تغير")


def run_team(src, request, out, say, ctl=None, report=None):
    """ينفذ الفريق على ملف src ويكتب النتيجة out. say(agent, text) يبث كلام الوكلاء أول بأول. يرجع ملخص.
    report(key, value) يحدث حالة المهمة (التحليل، الخطة، الفحوصات) حتى التطبيق يعرضها."""
    t0 = time.time()
    _ctx.deadline = t0 + TIME_BUDGET
    ctl = ctl or Control()
    report = report or (lambda k, v: None)
    try:
        ctl.checkpoint("analyze")
        profile = analyze(src, say, report)
        intent = room.parse_intent(request)
        if intent:
            return _run_planned(src, request, out, say, t0, ctl, report, profile, intent)
        ctl.checkpoint("plan")
        res = _run_team(src, request, out, say, t0)
        if res.get("changed"):
            ctl.checkpoint("verify")
            info = json.loads(engine("info", out))
            res["checks"] = verify(out, [t for t in res.get("tasks", []) if t.get("do") == "preset"], info["fps"], say, report)
            room.remember(DATA, profile, {"request": request, "plan": [task_label(t) for t in res.get("tasks", [])],
                                          "ok": all(c["ok"] for c in res["checks"]), "failed": _failed_ids(res["checks"])})
        return res
    finally:
        _ctx.deadline = None


def _failed_ids(checks):
    return sorted({x["id"] for c in checks for x in c["checks"] if not x["ok"]})


def analyze(src, say, report):
    """«محلل الشخصية»: يقرا الهيكل كله بالمحرك محلياً (بدون نموذج) ويستعمل الذاكرة إذا الهيكل ما تغير."""
    p = query(src, "character_profile")
    mem = room.load_memory(DATA, p.get("signature") or "-")
    cp = room.compact_profile(p)
    report("profile", cp)
    ch = (p.get("characters") or [{}])[0]
    parts = ch.get("parts") or {}
    kinds = {"biped": "شخصية على رجلين", "quadruped": "حيوان على أربع", "bird": "طير", "creature": "مخلوق", "object": "جسم"}
    found = [n for k, n in (("head", "راس"), ("neck", "رقبة"), ("spine", "عمود"), ("pelvis", "حوض")) if parts.get(k)]
    for k, n in (("arms", "ذراع"), ("legs", "رجل"), ("wings", "جناح"), ("tail", "ذيل"), ("ears", "أذن"), ("hair", "شعر")):
        if parts.get(k):
            found.append(f"{parts[k]} {n}")
    say("analyst", f"حللت الشخصية: {kinds.get(ch.get('kind'), 'شخصية')}، {p.get('bone_count', 0)} عظمة ({p.get('usable_bones', 0)} صالحة)، "
                   f"{p.get('layers', 0)} طبقة ({p.get('bound_layers', 0)} مربوطة). الأجزاء: {'، '.join(found) or 'ما بانت'}. "
                   f"تباوع {'يمين' if (p.get('facing') or 1) > 0 else 'يسار'}.")
    if p.get("ik_chains"):
        say("rigger", f"بيها {p['ik_chains']} سلسلة IK (مثل موهو)؛ أحرك أهدافها ويا الرجل حتى القدم تمشي صح.")
    if p.get("issues"):
        say("rigger", "عظام ما تحرك شي (مساعدة أو أهداف): " + "، ".join(str(i["bone"]) for i in p["issues"][:5]))
    if mem:
        h = mem.get("history") or []
        same = mem.get("profile", {}).get("signature") == p.get("signature")
        say("analyst", f"أتذكر هالشخصية: {len(h)} حركة سابقة" + (f"، وعندي {len(mem.get('fixes') or {})} تصحيح ناجح محفوظ." if mem.get("fixes") else ".")
            + ("" if same else " الهيكل تغير، فعدت التحليل."))
    p["_memory"] = mem
    return p


def verify(path, tasks, fps, say, report):
    """«الناقد البصري»: يفحص كل حركة بالمحرك (حركة، اتجاه، وصول، داخل اللوحة، تشوه، القدم، توقيت، الطبقات)."""
    out = []
    for t in tasks:
        r = query(path, "motion_check", room.expectation(t, fps))
        out.append({"id": t["id"], "ok": bool(r.get("ok")), "checks": r.get("checks", []), "dx": r.get("dx")})
        bad = [c for c in r.get("checks", []) if not c["ok"]]
        if bad:
            # عينات أكثر للفحص الفاشل حتى نتأكد إنه مو صدفة
            r2 = query(path, "motion_check", dict(room.expectation(t, fps), samples=21))
            bad = [c for c in r2.get("checks", []) if not c["ok"]]
            out[-1].update(ok=not bad, checks=r2.get("checks", []))
        say("critic", f"{t['id']} {task_label(t)}: " + ("كل الفحوصات نجحت ✅ (" + "، ".join(room.CHECK_AR.get(c["id"], c["id"]) for c in r["checks"]) + ")"
                       if not bad else "ملاحظات: " + "؛ ".join(c["note"] for c in bad)))
    report("checks", out)
    return out


def _run_planned(src, request, out, say, t0, ctl, report, profile, intent):
    """الطلب انفهم كامل بدون نموذج: المخطط يبني الخطة، المحرّك ينفذ، الناقد يفحص، والمصحّح يعيد إذا لزم."""
    info = json.loads(engine("info", src))
    fps = info["fps"]
    tasks = intent["tasks"]
    say("director", f"فهمت الطلب: «{request}».")
    ctl.checkpoint("plan")
    plan = []
    for t in tasks:
        d = {1: "يمين", -1: "يسار"}.get(t.get("direction"), "")
        bits = [PRESETS[t["preset"]], f"{t['seconds']:g} ثانية"]
        if d:
            bits.append(d)
        if t.get("from_edge"):
            bits.append("من حافة اللوحة للحافة الثانية")
        if t.get("ease") != "linear":
            bits.append({"in": "يبدي بطيء ويسرّع", "out": "يبطّي بالنهاية", "in_out": "يبدي ويخلص بهدوء"}[t["ease"]])
        if t.get("turn"):
            bits.append("يستدير")
        plan.append(f"{t['id']}: " + "، ".join(bits) + f" ({t['start']:g}–{t['end']:g} ث)")
    report("plan", plan)
    say("planner", "الخطة: " + " ← ".join(plan))
    if intent.get("three_quarter"):
        if profile.get("three_quarter"):
            say("planner", "الشخصية عندها منظر ثلاثة أرباع، راح أستعمله.")
        elif profile.get("turn_controls"):
            say("planner", "الشخصية ما عندها منظر ثلاثة أرباع كامل للجسم؛ عندها بس «" + "، ".join(profile["turn_controls"]) + "» تلف الراس. فالمشي راح يكون بمنظر الرسمة الحالي، وما أدّعي ثلاثة أرباع.")
        else:
            say("planner", "الشخصية ما بيها منظر ثلاثة أرباع (لا اتجاهات ولا طبقات تبديل له)، فالمشي راح يكون بمنظر الرسمة الحالي. تكدر تضيف منظر ثلاثة أرباع من غرفة الاتجاهات.")
    ch = (profile.get("characters") or [{}])[0]
    legs = (ch.get("parts") or {}).get("legs", 0)
    if any(t["preset"] in ("walk", "run", "walk_in_place") for t in tasks) and not legs:
        say("rigger", "ما لقيت رجلين بالهيكل؛ الشخصية راح تنتقل بدون خطوات حقيقية.")
    work = out + ".work.risha"
    ctl.checkpoint("rig")
    if profile.get("bone_count", 0) == 0:
        say("rigger", "ماكو عظام. دا أبني هيكل تلقائي وأربطه بالرسم.")
        run_steps(src, [{"m": "auto_build_skeleton", "a": {"replace": False}}], work)
        if json.loads(engine("info", work))["bones"] == 0:
            raise TeamError("ما كدرت أبني هيكل لهالرسمة")
        say("rigger", f"انبنى هيكل بـ{json.loads(engine('info', work))['bones']} عظمة.")
    else:
        shutil.copyfile(src, work)
    fixes_mem = ((profile.get("_memory") or {}).get("fixes")) or {}
    worked = []
    try:
        for attempt in range(3):
            ctl.checkpoint("animate")
            steps, total = build_task_steps(fps, tasks, {}, {})
            if intent.get("physics"):
                steps.append({"m": "auto_physics", "a": {}})
            log = run_steps(work, steps, out)
            keys = sum(int(x) for x in re.findall(r'"keys":(\d+)', log))
            say("animator", (f"نفذت الخطة بالمحرك: {keys} مفتاح، والمدة {total / fps:g} ثانية." if attempt == 0 else f"عدت التنفيذ بعد التصحيح ({keys} مفتاح)."))
            warns = []
            for line in log.splitlines():
                if line.startswith("apply_preset:"):
                    try:
                        warns += [w for w in json.loads(line.split(":", 1)[1]).get("warnings", []) if w not in warns]
                    except Exception:
                        pass
            if warns and attempt == 0:
                say("animator", "ملاحظات المحرك: " + "؛ ".join(warns))
            if intent.get("physics") and attempt == 0:
                say("physics", "شغلت فيزياء المحرك على الأجزاء الحرة (شعر، ذيل، ملابس) إذا موجودة.")
            ctl.checkpoint("verify")
            checks = verify(out, tasks, fps, say, report)
            failed = {c["id"]: [x for x in c["checks"] if not x["ok"]] for c in checks if not c["ok"]}
            if not failed:
                break
            if attempt == 2 or remaining() < 10:
                say("critic", "بعد بيها ملاحظات وما ضل وقت للتصحيح؛ النسخة انحفظت والملاحظات مكتوبة.")
                break
            ctl.checkpoint("correct")
            new = []
            for t in tasks:
                if t["id"] in failed:
                    t2, done = room.correction_for(t, failed[t["id"]], fixes_mem)
                    worked += done
                    say("corrector", f"{t['id']}: " + "؛ ".join(f"{room.CHECK_AR.get(d['check'], d['check'])} ← {d['fix'].get('why', '')}" for d in done) if done else f"{t['id']}: ما عندي تصحيح آلي لهالملاحظة")
                    new.append(t2)
                else:
                    new.append(t)
            if new == tasks:
                break
            tasks = new
    finally:
        os.path.exists(work) and os.remove(work)
    ok = all(c["ok"] for c in checks)
    room.remember(DATA, profile, {"request": request, "plan": plan, "ok": ok, "failed": _failed_ids(checks),
                                  "fixes_worked": worked if ok else []})
    took = time.time() - t0
    say("director", (f"خلصنا ✅ بـ{took:.0f} ثانية، وكل الفحوصات نجحت. اضغط «اعتماد» حتى تنحفظ نسخة جديدة." if ok
                     else f"خلصنا بـ{took:.0f} ثانية، بس بعد بيها ملاحظات: {', '.join(room.CHECK_AR.get(x, x) for x in _failed_ids(checks))}."))
    return {"changed": True, "seconds": tasks[-1]["end"], "tasks": tasks, "plan": plan, "checks": checks,
            "approved": ok, "took": round(took, 1), "planned": True}


def _run_team(src, request, out, say, t0):
    from concurrent.futures import ThreadPoolExecutor
    request = (request or "").strip()[:800]
    if not request:
        raise TeamError("اكتب شنو تريد الفريق يسوي")
    info = json.loads(engine("info", src))
    presets_ok = {p["id"] for p in query(src, "presets")}
    say("director", f"استلمت الطلب: «{request}». دا أدرس المشروع «{info['name']}».")
    d = ask_json(DIRECTOR_SYS, f"الطلب: {request}\nالمشروع: «{info['name']}»، {info['bones']} عظمة.", 600)
    beats = [str(b).strip() for b in (d.get("beats") or []) if str(b).strip()][:20]
    if d.get("say"):
        say("director", str(d["say"]).strip())
    if not beats:
        say("director", "هذا الطلب مو تحريك، فما غيرت المشروع.")
        shutil.copyfile(src, out)
        return {"changed": False, "seconds": info["frames"] / max(1, info["fps"]), "tasks": []}
    say("director", "المقاطع: " + " ← ".join(beats))

    # المنسّق والخبير بنفس الوقت
    work = out + ".work.risha"
    chars = query(src, "characters") if info["bones"] else []
    cast = ("\nشخصيات المشهد:\n" + "\n".join(f"{c['index']}. {c['name']} ({', '.join(c['roles'][:14])})" for c in chars)) if chars else ""
    with ThreadPoolExecutor(2) as ex:
        fc = ex.submit(ask_json, COORD_SYS, "المقاطع بالترتيب:\n" + "\n".join(f"{i + 1}. {b}" for i, b in enumerate(beats)) + cast, 900)
        if info["bones"] == 0:
            ch = query(src, "analyze_character")
            say("rigger", f"ماكو عظام. حللت الرسمة: {ch.get('kind') or ch.get('type') or 'شخصية'}. دا أبني الهيكل تلقائياً.")
            run_steps(src, [{"m": "auto_build_skeleton", "a": {"replace": False}}], work)
            if json.loads(engine("info", work))["bones"] == 0:
                raise TeamError("ما كدرت أبني هيكل لهالرسمة")
        else:
            shutil.copyfile(src, work)
        roles = query(work, "bone_roles")
        say("rigger", f"الهيكل جاهز: {len(roles)} عظمة ({', '.join(sorted({r['role'] or r['name'] for r in roles})[:12])}).")
        tasks = plan_tasks(fc.result().get("tasks"), presets_ok, chars)
    # كل شخصية وعظامها واتجاهها
    who_roles = {str(c["index"]): query(work, "bone_roles", {"who": str(c["index"])}) for c in chars}
    who_face = {str(c["index"]): query(work, "facing", {"who": str(c["index"])}) for c in chars}
    if not tasks:
        raise TeamError("المنسّق ما طلع مهام صالحة من الطلب")
    say("coordinator", f"قسمت الشغل لـ{len(tasks)} مهام بالترتيب: " +
        " ← ".join(f"{t['id']} {task_label(t)} ({t['start']:g}-{t['end']:g} ث)" for t in tasks))

    # عمّال الوضعيات بالتوازي
    face0 = query(work, "facing")
    pose_tasks = [t for t in tasks if t["do"] == "pose"]
    poses = {}
    if pose_tasks:
        say("coordinator", f"وزعت {len(pose_tasks)} وضعية على العمّال يشتغلون سوا.")
        with ThreadPoolExecutor(min(6, len(pose_tasks))) as ex:
            futs = {t["id"]: ex.submit(pose_worker, t, who_roles.get(t.get("who"), roles), who_face.get(t.get("who"), face0)) for t in pose_tasks}
            for tid, f in futs.items():
                try:
                    poses[tid] = f.result()
                except TeamError as e:
                    poses[tid] = []
                    log_note(f"worker {tid}: {e}")
        for t in pose_tasks:
            b = poses.get(t["id"]) or []
            say("workers", f"{t['id']} «{t['desc']}»: " + (", ".join(f"{x['bone']} {x.get('rot', 0):+g}°" for x in b[:6]) if b else "ما كدرت أترجمها لوضعية"))

    factors, verdict, rep, notes = {}, {"ok": True}, {}, []
    for attempt in range(2):
        steps, total = build_task_steps(info["fps"], tasks, poses, factors)
        log = run_steps(work, steps, out)
        keys = sum(int(x) for x in __import__("re").findall(r'"keys":(\d+)', log))
        say("animator", (f"نفذت {len(steps) - 2} مهمة بالمحرك: {keys} مفتاح، والمدة {total / info['fps']:g} ثانية." if attempt == 0
                         else f"صلحت ونفذت من جديد ({keys} مفتاح)."))
        rep, notes = review(out, tasks, info["fps"], total)
        # فحص المحرك نفسه للمشي والركض (نفس فحوصات المسار المخطط): داخل اللوحة، القدم، الانزلاق...
        engine_bad = {}
        for t in tasks:
            if t["do"] == "preset" and t["preset"] in ("walk", "run"):
                fails = [c for c in query(out, "motion_check", room.expectation(t, info["fps"])).get("checks", []) if not c["ok"]]
                if fails:
                    engine_bad[t["id"]] = fails
                    rep.setdefault(t["id"], {})["ok"] = False
                    notes.append(f"{t['id']}: " + "، ".join(c["note"] for c in fails))
        # المراجع شاف الشخصية طالعة برا اللوحة بمشي/ركض: نفس تصحيح «داخل اللوحة» (المسار ينحسب داخل الحدود)
        for t in tasks:
            if rep.get(t["id"], {}).get("outside") and t["do"] == "preset" and t["preset"] in ("walk", "run") and not t.get("across"):
                engine_bad.setdefault(t["id"], []).append({"id": "inside", "ok": False, "note": "طالعة برا اللوحة"})
        # المشي الي قبل الاستدارة لازم يبقى بالحدود هم (الاستدارة تصير بمكان نهايته)
        for i, t in enumerate(tasks):
            if t["id"] in engine_bad and t.get("turn"):
                for prev in tasks[:i][::-1]:
                    if prev["do"] == "preset" and prev["preset"] in ("walk", "run"):
                        if not prev.get("across"):
                            engine_bad.setdefault(prev["id"], []).append({"id": "inside", "ok": False, "note": "قبل الاستدارة"})
                        break
        bad = [k for k, v in rep.items() if v.get("ok") is False]
        say("reviewer", f"رسمت {len(tasks) * 3} إطار وفحصت كل مهمة: {len(tasks) - len(bad)} من {len(tasks)} سليمة."
            + (" " + "؛ ".join(notes) if notes else ""))
        if not bad and not notes and not engine_bad:
            verdict = {"ok": True}
            say("critic", "كل مقطع انقاس وطلع مثل الطلب. مقبول ✅")
            break
        if attempt == 1 or remaining() < 18:
            verdict = {"ok": not bad}
            say("critic", "تمام بشكل عام." if not bad else "بعد بيها ملاحظات، بس الوقت خلص؛ النسخة انحفظت وتكدر تعدلها.")
            break
        verdict = ask_json(CRITIC_SYS, f"الطلب: {request}\nالمهام: {json.dumps(tasks, ensure_ascii=False)}\n"
                                       f"تقرير المراجع: {json.dumps(rep, ensure_ascii=False)}\nملاحظات: {notes}", 500)
        say("critic", str(verdict.get("say", "")).strip() or ("مقبول." if verdict.get("ok") else "يحتاج تعديل."))
        if verdict.get("ok"):
            break
        for i, t in enumerate(tasks):
            if t["id"] in engine_bad:
                tasks[i], done = room.correction_for(t, engine_bad[t["id"]], {})
                if done:
                    say("corrector", f"{t['id']}: " + "؛ ".join(f"{room.CHECK_AR.get(d['check'], d['check'])} ← {d['fix'].get('why', '')}" for d in done))
        redo = {}
        for fx in verdict.get("fixes") or []:
            tid = str(fx.get("id", ""))
            if fx.get("strength_factor") is not None:
                factors[tid] = _num(fx["strength_factor"], 0.5, 1.8, 1)
            if fx.get("redo") and any(t["id"] == tid and t["do"] == "pose" for t in tasks):
                redo[tid] = str(fx["redo"])[:200]
        for tid in bad:   # الي فشل وما انذكر: نقويه
            factors.setdefault(tid, 1.4)
        if redo:
            with ThreadPoolExecutor(min(6, len(redo))) as ex:
                futs = {tid: ex.submit(pose_worker, t, who_roles.get(t.get("who"), roles), who_face.get(t.get("who"), face0), h) for tid, h in redo.items() for t in tasks if t["id"] == tid}
                for tid, f in futs.items():
                    try:
                        poses[tid] = f.result() or poses.get(tid, [])
                    except TeamError:
                        pass
            say("workers", "عدت الوضعيات: " + "، ".join(redo))
    os.path.exists(work) and os.remove(work)
    took = time.time() - t0
    say("director", (f"خلصنا ✅ بـ{took:.0f} ثانية، وانحفظت نسخة جديدة من المشروع." if verdict.get("ok")
                     else f"خلصنا بـ{took:.0f} ثانية، بس الناقد عنده ملاحظات؛ النسخة انحفظت وتكدر تعدلها."))
    return {"changed": True, "seconds": tasks[-1]["end"], "tasks": tasks, "review": rep, "approved": bool(verdict.get("ok")),
            "took": round(took, 1)}


# ───────────────────────── الربط والمهام ─────────────────────────
def _load(name, default):
    try:
        with open(os.path.join(DATA, name)) as f:
            return json.load(f)
    except Exception:
        return default


def _save(name, v):
    os.makedirs(DATA, exist_ok=True)
    p = os.path.join(DATA, name)
    with open(p + ".tmp", "w") as f:
        json.dump(v, f)
    os.chmod(p + ".tmp", 0o600)
    os.replace(p + ".tmp", p)


def new_pair_code():
    """رمز ربط لمرة وحدة، يعيش 15 دقيقة (البوت يطلعه لصاحبه بأمر /app)."""
    code = secrets.token_urlsafe(12)
    with _lock:
        pairs = {k: v for k, v in _load("pairs.json", {}).items() if v > time.time()}
        pairs[hashlib.sha256(code.encode()).hexdigest()] = time.time() + 900
        _save("pairs.json", pairs)
    return code


def redeem(code):
    h = hashlib.sha256((code or "").encode()).hexdigest()
    with _lock:
        pairs = _load("pairs.json", {})
        if pairs.pop(h, 0) < time.time():
            _save("pairs.json", pairs)
            return None
        _save("pairs.json", pairs)
        token = secrets.token_urlsafe(32)
        dev = _load("devices.json", {})
        dev[hashlib.sha256(token.encode()).hexdigest()] = {"at": int(time.time())}
        _save("devices.json", dev)
    return token


def authorized(token):
    return bool(token) and hashlib.sha256(token.encode()).hexdigest() in _load("devices.json", {})


JOBS = {}
CONTROLS = {}


def load_jobs():
    """بعد إعادة تشغيل الخادم: المهام القديمة ترجع (الي جانت شغالة تنعلم «انقطعت»)، والتطبيق يكدر يجيب نتيجتها."""
    root = os.path.join(DATA, "jobs")
    for jid in os.listdir(root) if os.path.isdir(root) else []:
        try:
            with open(os.path.join(root, jid, "job.json")) as f:
                j = json.load(f)
        except Exception:
            continue
        if j.get("status") == "running":
            j["status"] = "failed"; j["error"] = "الخادم انعاد تشغيله أثناء الشغل؛ ارسل الطلب مرة ثانية"
        JOBS[jid] = j


def start_job(project_bytes, request):
    jid = uuid.uuid4().hex[:16]
    d = os.path.join(DATA, "jobs", jid)
    os.makedirs(d, exist_ok=True)
    with open(os.path.join(d, "in.risha"), "wb") as f:
        f.write(project_bytes)
    job = {"id": jid, "status": "running", "lines": [], "error": "", "summary": None, "request": request, "at": time.time(),
           "stage": "", "plan": [], "profile": None, "checks": [], "paused": False}
    JOBS[jid] = job
    ctl = Control()
    CONTROLS[jid] = ctl

    def persist():
        try:
            with open(os.path.join(d, "job.json"), "w") as f:
                json.dump(job, f, ensure_ascii=False)
        except Exception:
            pass

    def say(agent, text):
        job["lines"].append({"agent": agent, "name": AGENTS.get(agent, agent), "text": text})
        persist()

    def report(k, v):
        job[k] = v
        persist()
    ctl.on_stage = lambda st: report("stage", st)

    def work():
        try:
            job["summary"] = run_team(os.path.join(d, "in.risha"), request, os.path.join(d, "out.risha"), say, ctl, report)
            job["status"] = "done"
        except Exception as e:
            job["error"] = str(e)[:300] if isinstance(e, TeamError) else f"خطأ داخلي: {type(e).__name__}"
            say("director", "ما كملنا: " + job["error"])
            job["status"] = "cancelled" if ctl.cancel.is_set() else "failed"
        persist()
        CONTROLS.pop(jid, None)
        for k in [k for k, v in JOBS.items() if time.time() - v["at"] > 6 * 3600]:
            JOBS.pop(k, None)
            shutil.rmtree(os.path.join(DATA, "jobs", k), ignore_errors=True)

    threading.Thread(target=work, daemon=True).start()
    return jid


class H(BaseHTTPRequestHandler):
    def log_message(self, *a):
        pass

    def _send(self, code, obj=None, raw=None, ctype="application/json; charset=utf-8"):
        body = raw if raw is not None else json.dumps(obj, ensure_ascii=False).encode()
        self.send_response(code)
        self.send_header("Content-Type", ctype)
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def _path(self):
        p = self.path.split("?")[0]
        return p[len("/risha"):] if p.startswith("/risha/") else p

    def _auth(self):
        t = (self.headers.get("Authorization") or "").removeprefix("Bearer ").strip()
        if not authorized(t):
            self._send(401, {"error": "التطبيق مو مربوط؛ اكتب /app ببوت ريشة وانسخ الرمز"})
            return False
        return True

    def do_GET(self):
        p = self._path()
        if p == "/health":
            base, model, key = llm_config()
            return self._send(200, {"ok": True, "agents": AGENTS, "model": bool(base and model and key)})
        if not self._auth():
            return
        parts = p.strip("/").split("/")
        if len(parts) >= 3 and parts[:2] == ["v1", "jobs"]:
            job = JOBS.get(parts[2])
            if not job:
                return self._send(404, {"error": "المهمة مو موجودة"})
            if len(parts) == 3:
                return self._send(200, {k: job.get(k) for k in ("id", "status", "lines", "error", "summary", "stage", "plan", "profile", "checks", "paused")})
            if parts[3] == "result" and job["status"] == "done":
                with open(os.path.join(DATA, "jobs", job["id"], "out.risha"), "rb") as f:
                    return self._send(200, raw=f.read(), ctype="application/octet-stream")
        self._send(404, {"error": "not found"})

    def do_POST(self):
        p = self._path()
        n = int(self.headers.get("Content-Length", "0") or 0)
        if p == "/pair":
            try:
                code = json.loads(self.rfile.read(min(n, 4096)) or b"{}").get("code", "")
            except Exception:
                return self._send(400, {"error": "bad json"})
            time.sleep(1.0)
            tok = redeem(code)
            return self._send(200, {"token": tok, "agents": AGENTS}) if tok else self._send(403, {"error": "الرمز غلط أو انتهى؛ اطلب رمز جديد بأمر /app"})
        if not self._auth():
            return
        parts = p.strip("/").split("/")
        if len(parts) == 4 and parts[:2] == ["v1", "jobs"] and parts[3] in ("pause", "resume", "cancel"):
            job, ctl = JOBS.get(parts[2]), CONTROLS.get(parts[2])
            if not job:
                return self._send(404, {"error": "المهمة مو موجودة"})
            if not ctl:
                return self._send(409, {"error": "المهمة خلصت"})
            if parts[3] == "pause":
                ctl.pause.set(); job["paused"] = True
            elif parts[3] == "resume":
                ctl.pause.clear(); job["paused"] = False
            else:
                ctl.cancel.set(); ctl.pause.clear()
            return self._send(200, {"ok": True, "paused": job["paused"]})
        if p == "/v1/jobs":
            if n > MAX_PROJECT * 4 // 3 + 4096:
                return self._send(413, {"error": "المشروع كبير"})
            try:
                body = json.loads(self.rfile.read(n))
                data = base64.b64decode(body.get("project_b64", ""), validate=True)
            except Exception:
                return self._send(400, {"error": "طلب غلط"})
            if not data:
                return self._send(400, {"error": "ماكو مشروع"})
            if sum(1 for j in JOBS.values() if j["status"] == "running") >= 3:
                return self._send(429, {"error": "الفريق مشغول، جرب بعد دقيقة"})
            return self._send(200, {"id": start_job(data, str(body.get("request", "")))})
        self._send(404, {"error": "not found"})


def serve():
    os.makedirs(DATA, exist_ok=True)
    load_jobs()
    srv = ThreadingHTTPServer(("127.0.0.1", PORT), H)
    print(f"risha agents on 127.0.0.1:{PORT}", flush=True)
    srv.serve_forever()


if __name__ == "__main__":
    if len(sys.argv) >= 4 and sys.argv[1] == "team":
        # risha_agents.py team IN.risha OUT.risha "الطلب" — تشغيل مباشر للفحص
        s = run_team(sys.argv[2], sys.argv[4] if len(sys.argv) > 4 else "", sys.argv[3], lambda a, t: print(f"[{AGENTS.get(a, a)}] {t}", flush=True))
        print(json.dumps(s, ensure_ascii=False))
    elif len(sys.argv) >= 2 and sys.argv[1] == "llm-check":
        print(chat("رد بكلمة وحدة.", "قل: تمام", 20).strip()[:50])
    else:
        serve()
