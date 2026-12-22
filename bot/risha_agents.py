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
import base64, hashlib, json, os, secrets, shutil, subprocess, sys, tempfile, threading, time, urllib.request, uuid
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
}
PRESETS = {
    "walk": "مشي للأمام", "run": "ركض", "walk_in_place": "مشي بمكانه", "jump": "قفز", "wave": "تلويح",
    "idle": "وقوف وتنفّس", "nod": "هز الرأس", "tail_wag": "هز الذيل", "flap": "رفرفة الأجنحة", "bounce": "نطّ كرتوني",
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
                with urllib.request.urlopen(req, timeout=90) as r:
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
            time.sleep(2 + attempt * 3)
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


def motion_score(path, frames):
    """يرسم 5 إطارات بالمحرك ويقيس كم بكسل تغيّر بينها (0..1)، وهل الشخصية طلعت برا اللوحة."""
    try:
        from PIL import Image, ImageChops
    except ImportError:
        Image = None
    tmp = tempfile.mkdtemp(prefix="risha-crit-")
    try:
        picks = sorted({0, frames // 4, frames // 2, frames * 3 // 4, max(0, frames - 1)})
        imgs = []
        for i, f in enumerate(picks):
            p = os.path.join(tmp, f"{i}.png")
            engine("png", path, p, "--frame", f, "--scale", 0.2)
            imgs.append(p)
        if Image is None:
            sizes = [os.path.getsize(p) for p in imgs]
            return {"moved": round(len(set(sizes)) / len(sizes), 3), "travel": 0.0, "frames_checked": len(picks), "empty_frames": 0}
        ims = [Image.open(p).convert("L") for p in imgs]
        moved, empty = 0.0, 0

        # الخلفية = الوسيط لكل بكسل بين إطارات العينة (الأرض والسماء ثابتة، الشخصية تتحرك)؛ بشبكة مقارنات lighter/darker
        srt = list(ims)
        for i in range(len(srt)):
            for j in range(len(srt) - 1 - i):
                lo, hi = ImageChops.darker(srt[j], srt[j + 1]), ImageChops.lighter(srt[j], srt[j + 1])
                srt[j], srt[j + 1] = lo, hi
        median = srt[len(srt) // 2]

        def center_x(im):
            box = ImageChops.difference(im, median).point(lambda v: 255 if v > 24 else 0).getbbox()
            return None if box is None else (box[0] + box[2]) / 2 / im.width
        cs = [c for c in (center_x(im) for im in ims) if c is not None]
        travel = round(max(cs) - min(cs), 3) if len(cs) >= 2 else 0.0
        for a, b in zip(ims, ims[1:]):
            d = ImageChops.difference(a, b).point(lambda v: 255 if v > 24 else 0)
            moved = max(moved, sum(d.histogram()[255:]) / (a.width * a.height))
        for im in ims:
            bg = im.getpixel((0, 0))
            if im.point(lambda v, bg=bg: 255 if abs(v - bg) > 24 else 0).histogram()[255] < im.width * im.height * 0.002:
                empty += 1
        return {"moved": round(moved, 4), "travel": travel, "frames_checked": len(picks), "empty_frames": empty}
    finally:
        shutil.rmtree(tmp, ignore_errors=True)


# ───────────────────────── الفريق ─────────────────────────
DIRECTOR_SYS = """إنت «المخرج» بفريق استوديو ريشة للتحريك. تفهم طلب المستخدم (عربي/عراقي) وتطلع خطة حركة لشخصية بالعظام.
الحركات المتاحة فقط (id: الاسم): """ + "، ".join(f"{k}: {v}" for k, v in PRESETS.items()) + """
رجّع JSON فقط بهالشكل:
{"say": "جملة قصيرة للفريق بالعراقي تشرح الخطة",
 "seconds": رقم بين 1 و30 (مدة المشروع كلها),
 "moves": [{"preset": "id", "from_sec": رقم, "to_sec": رقم, "across": true/false (يمشي من بداية اللوحة لنهايتها), "direction": 1 يمين أو -1 يسار أو 0, "strength": 0.3 إلى 2}]}
الحركات ما تتداخل بالوقت. إذا الطلب مو حركة (مثلاً رسم جديد) رجّع moves فارغة وبـsay اشرح شنو تكدر تسوي."""

CRITIC_SYS = """إنت «الناقد» بفريق ريشة. توصلك قياسات حقيقية من المحرك للحركة الي انكتبت:
moved = أكبر نسبة بكسلات تغيرت بين إطارات العينة (0 ماكو حركة؛ شخصية صغيرة تتحرك زين تعطي 0.01-0.05؛ أكثر من 0.4 مبالغة)،
travel = كم انتقل مركز الشخصية أفقياً كنسبة من عرض اللوحة (للمشي عبر اللوحة: أكثر من 0.4 يعني عبرت فعلاً)،
empty_frames = إطارات الشخصية بيها ما تبين. حكم إذا النتيجة تلبي الطلب.
رجّع JSON فقط: {"ok": true/false, "say": "رأيك بجملة أو جملتين بالعراقي", "strength_factor": رقم بين 0.5 و1.8 (إذا ok=false، لتعديل قوة الحركة)}"""


def plan_from_director(req, info, tree, presets_ok):
    user = (f"الطلب: {req}\n\nالمشروع: «{info['name']}» {info['width']}×{info['height']}، {info['fps']} إطار/ثانية، "
            f"{info['frames']} إطار، {info['layers']} طبقة، {info['bones']} عظمة.\n"
            f"العظام: {', '.join(b['name'] for b in tree.get('bones', [])[:40]) or 'ماكو'}")
    p = ask_json(DIRECTOR_SYS, user)
    seconds = max(1, min(MAX_SECONDS, int(round(float(p.get("seconds") or info["frames"] / max(1, info["fps"]))))))
    moves = []
    for m in p.get("moves") or []:
        pid = str(m.get("preset", ""))
        if pid not in presets_ok:
            continue
        a = max(0.0, min(seconds, float(m.get("from_sec", 0) or 0)))
        b = max(a, min(seconds, float(m.get("to_sec", seconds) or seconds)))
        if b - a < 0.2:
            continue
        moves.append({"preset": pid, "from_sec": a, "to_sec": b, "across": bool(m.get("across", False)),
                      "direction": max(-1, min(1, int(m.get("direction", 0) or 0))),
                      "strength": max(0.3, min(2.0, float(m.get("strength", 1) or 1)))})
    return str(p.get("say", "")).strip(), seconds, moves


def build_steps(fps, seconds, moves, factor=1.0):
    frames = seconds * fps
    steps = [{"m": "exec", "a": {"op": "set_doc", "frames": frames}}]
    for m in moves:
        steps.append({"m": "apply_preset", "a": {
            "name": m["preset"], "from": round(m["from_sec"] * fps), "to": min(frames - 1, round(m["to_sec"] * fps) - 1),
            "across": m["across"], "direction": m["direction"], "strength": round(max(0.3, min(2.0, m["strength"] * factor)), 3)}})
    return steps


def run_team(src, request, out, say):
    """ينفذ الفريق على ملف src ويكتب النتيجة out. say(agent, text) يبث كلام الوكلاء أول بأول. يرجع ملخص."""
    request = (request or "").strip()[:600]
    if not request:
        raise TeamError("اكتب شنو تريد الفريق يسوي")
    info = json.loads(engine("info", src))
    presets_ok = {p["id"] for p in query(src, "presets")}
    tree = query(src, "skeleton_tree")
    say("director", f"استلمت الطلب: «{request}». دا أدرس المشروع «{info['name']}».")
    d_say, seconds, moves = plan_from_director(request, info, tree, presets_ok)
    if d_say:
        say("director", d_say)
    if not moves:
        say("director", "هذا الطلب ما يحتاج حركة من الحركات المتوفرة، فما غيرت المشروع.")
        shutil.copyfile(src, out)
        return {"changed": False, "seconds": info["frames"] / max(1, info["fps"]), "moves": []}
    say("director", "الخطة: " + "، ثم ".join(f"{PRESETS[m['preset']]} من {m['from_sec']:g} لـ{m['to_sec']:g} ثانية"
                                             + (" عبر اللوحة" if m["across"] else "") for m in moves) + f". المدة {seconds} ثانية.")

    work = out + ".work.risha"
    if info["bones"] == 0:
        ch = query(src, "analyze_character")
        kind = ch.get("kind") or ch.get("type") or "شخصية"
        say("rigger", f"ماكو عظام. حللت الرسمة: {kind}. دا أبني الهيكل تلقائياً.")
        run_steps(src, [{"m": "auto_build_skeleton", "a": {"replace": False}}], work)
        n = json.loads(engine("info", work))["bones"]
        if n == 0:
            raise TeamError("ما كدرت أبني هيكل لهالرسمة")
        say("rigger", f"بنيت {n} عظمة وربطت الطبقات بيها.")
    else:
        shutil.copyfile(src, work)
        say("rigger", f"الشخصية بيها {info['bones']} عظمة جاهزة: {', '.join(b['name'] for b in tree['bones'][:8])}"
                      + ("…" if len(tree["bones"]) > 8 else "") + ".")

    factor, verdict, score = 1.0, None, None
    for attempt in range(2):
        log = run_steps(work, build_steps(info["fps"], seconds, moves, factor), out)
        keys = sum(int(x) for x in __import__("re").findall(r'"keys":(\d+)', log))
        say("animator", f"كتبت {len(moves)} حركة: {keys} مفتاح حركة على العظام، والمدة صارت {seconds} ثانية." if attempt == 0
            else f"عدلت قوة الحركة ×{factor:.2f} وكتبتها من جديد ({keys} مفتاح).")
        score = motion_score(out, seconds * info["fps"])
        say("critic", f"رسمت {score['frames_checked']} إطارات بالمحرك وقست: تغيّر الإطارات {score['moved'] * 100:.1f}٪، "
                      f"الانتقال عبر اللوحة {score['travel'] * 100:.0f}٪، إطارات فارغة {score['empty_frames']}.")
        verdict = ask_json(CRITIC_SYS, f"الطلب: {request}\nالخطة: {json.dumps(moves, ensure_ascii=False)}\nالقياس: {json.dumps(score)}", 300)
        say("critic", str(verdict.get("say", "")).strip() or ("مقبول." if verdict.get("ok") else "يحتاج تعديل."))
        if verdict.get("ok") or attempt == 1:
            break
        factor = max(0.5, min(1.8, float(verdict.get("strength_factor", 1.2) or 1.2)))
    os.path.exists(work) and os.remove(work)
    say("director", "خلصنا ✅ انحفظت نسخة جديدة من المشروع." if verdict.get("ok") else "خلصنا، بس الناقد عنده ملاحظات؛ النسخة انحفظت وتكدر تعدلها.")
    return {"changed": True, "seconds": seconds, "moves": moves, "score": score, "approved": bool(verdict.get("ok"))}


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


def start_job(project_bytes, request):
    jid = uuid.uuid4().hex[:16]
    d = os.path.join(DATA, "jobs", jid)
    os.makedirs(d, exist_ok=True)
    with open(os.path.join(d, "in.risha"), "wb") as f:
        f.write(project_bytes)
    job = {"id": jid, "status": "running", "lines": [], "error": "", "summary": None, "request": request, "at": time.time()}
    JOBS[jid] = job

    def say(agent, text):
        job["lines"].append({"agent": agent, "name": AGENTS.get(agent, agent), "text": text})

    def work():
        try:
            job["summary"] = run_team(os.path.join(d, "in.risha"), request, os.path.join(d, "out.risha"), say)
            job["status"] = "done"
        except Exception as e:
            job["error"] = str(e)[:300] if isinstance(e, TeamError) else f"خطأ داخلي: {type(e).__name__}"
            say("director", "ما كملنا: " + job["error"])
            job["status"] = "failed"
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
                return self._send(200, {k: job[k] for k in ("id", "status", "lines", "error", "summary")})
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
