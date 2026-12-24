#!/usr/bin/env python3
"""
خادم MCP لمحرك ريشة: يربط Claude (موصل مخصص Custom Connector) بمحرك ريشة الحقيقي على السيرفر.

- النقل: Streamable HTTP (JSON-RPC عبر POST) على 127.0.0.1:8099، وCaddy يقدمه بـHTTPS.
- الحماية: كل المسارات تحت /<رمز سري>/ ، الرمز بملف mcp_token (صلاحية 600) وما ينطبع بأي سجل.
- المشاريع: مجلد projects/ (نفس الي يحفظ بيه البوت الملفات الي تدزها بتلجرام). كل تعديل يحفظ نسخة قبله بـ projects/.versions/.
- بدون مكتبات خارجية (مكتبة بايثون القياسية فقط)، و PIL اختيارية للوحات الإطارات.
"""
import base64, glob, hashlib, hmac, io, json, os, re, shutil, subprocess, sys, tempfile, threading, time, urllib.request
import urllib.parse
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

ROOT = os.path.dirname(os.path.abspath(__file__))
ENGINE = os.environ.get("RISHA_ENGINE", os.path.join(ROOT, "risha"))
PROJECTS = os.environ.get("RISHA_PROJECTS", os.path.join(ROOT, "projects"))
EXAMPLES = os.path.join(ROOT, "examples")
OUTBOX = os.path.join(ROOT, "outbox")
FILES = os.path.join(ROOT, "mcp_files")          # ملفات للتنزيل عبر الرابط السري
PORT = int(os.environ.get("RISHA_MCP_PORT", "8099"))
TOKEN_FILE = os.path.join(ROOT, "mcp_token")
PUBLIC = os.environ.get("RISHA_MCP_PUBLIC", "")   # https://host — حتى نعطي روابط تنزيل
MAX_IMPORT = 80 * 1024 * 1024
VERSIONS_KEEP = 30
PROTOCOLS = ["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"]
METHODS = json.load(open(os.path.join(ROOT, "engine_methods.json"), encoding="utf-8")) if os.path.exists(os.path.join(ROOT, "engine_methods.json")) else {}
LOCK = threading.Lock()


def log(*a):
    print(time.strftime("%H:%M:%S"), *a, file=sys.stderr, flush=True)


def token():
    try:
        return open(TOKEN_FILE).read().strip()
    except OSError:
        return ""


class ToolError(Exception):
    pass


def eng(*args, timeout=180):
    r = subprocess.run([ENGINE, *args], capture_output=True, text=True, timeout=timeout)
    if r.returncode != 0:
        raise ToolError((r.stderr or r.stdout).strip()[-1500:] or "engine failed")
    return r.stdout.strip()


def safe_name(n):
    n = os.path.basename(str(n or "")).strip()
    if not n or n.startswith(".") or "/" in n or "\\" in n:
        raise ToolError("اسم ملف غير صالح")
    return n


def project_path(name, must=True):
    n = safe_name(name)
    if not n.endswith(".risha"):
        n += ".risha"
    for d in (PROJECTS, EXAMPLES):
        p = os.path.join(d, n)
        if os.path.isfile(p):
            return p
    if must:
        raise ToolError(f"ما لگيت المشروع «{n}». استخدم list_projects.")
    return os.path.join(PROJECTS, n)


def snapshot(p):
    """نسخة قبل كل تعديل حتى نكدر نرجع."""
    if not p.startswith(PROJECTS) or not os.path.exists(p):
        return
    vd = os.path.join(PROJECTS, ".versions")
    os.makedirs(vd, exist_ok=True)
    base = os.path.basename(p)[:-6]
    shutil.copy2(p, os.path.join(vd, f"{base}@{time.strftime('%Y%m%d-%H%M%S')}.risha"))
    old = sorted(glob.glob(os.path.join(vd, glob.escape(base) + "@*.risha")))
    for f in old[:-VERSIONS_KEEP]:
        os.remove(f)


def writable(p, save_as):
    """الأمثلة تنقرأ بس؛ التعديل عليها ينحفظ كنسخة بمجلد المشاريع."""
    if save_as:
        return project_path(save_as, must=False)
    if p.startswith(EXAMPLES):
        return os.path.join(PROJECTS, os.path.basename(p))
    return p


def png_content(path, max_side=1400):
    b = open(path, "rb").read()
    try:
        from PIL import Image
        im = Image.open(io.BytesIO(b))
        if max(im.size) > max_side:
            im.thumbnail((max_side, max_side))
        bio = io.BytesIO(); im.convert("RGB").save(bio, "JPEG", quality=85)
        return {"type": "image", "data": base64.b64encode(bio.getvalue()).decode(), "mimeType": "image/jpeg"}
    except Exception:
        return {"type": "image", "data": base64.b64encode(b).decode(), "mimeType": "image/png"}


def publish(path, caption="", telegram=False):
    """يحط ملف بمجلد التنزيل (رابط سري) وإذا طلب يدزه لصاحب البوت بتلجرام."""
    os.makedirs(FILES, exist_ok=True)
    name = time.strftime("%m%d-%H%M%S-") + os.path.basename(path)
    shutil.copy2(path, os.path.join(FILES, name))
    for f in sorted(glob.glob(os.path.join(FILES, "*")))[:-60]:
        os.remove(f)
    if telegram:
        os.makedirs(OUTBOX, exist_ok=True)
        shutil.copy2(path, os.path.join(OUTBOX, name))
        if caption:
            open(os.path.join(OUTBOX, os.path.splitext(name)[0] + ".txt"), "w", encoding="utf-8").write(caption)
    pub = PUBLIC
    try:  # رابط النفق يتغير إذا انعاد تشغيله؛ السكربت يكتبه بهذا الملف
        pub = open(os.path.join(ROOT, "mcp_public")).read().strip() or PUBLIC
    except OSError:
        pass
    url = f"{pub}/{token()}/files/{urllib.request.quote(name)}" if pub else ""
    return name, url


# ---------------------------------------------------------------- الأدوات

def t_list_projects(a):
    out = []
    for d, kind in ((PROJECTS, "project"), (EXAMPLES, "example")):
        for p in sorted(glob.glob(os.path.join(d, "*.risha")), key=os.path.getmtime, reverse=True):
            out.append({"name": os.path.basename(p), "kind": kind, "kb": os.path.getsize(p) // 1024,
                        "modified": time.strftime("%Y-%m-%d %H:%M", time.localtime(os.path.getmtime(p)))})
    q = (a.get("filter") or "").lower()
    if q:
        out = [o for o in out if q in o["name"].lower()]
    return [{"type": "text", "text": json.dumps(out[:300], ensure_ascii=False)}]


def t_info(a):
    p = project_path(a["project"])
    info = json.loads(eng("info", p))
    for m in ("layers", "bones", "skeleton_tree", "controllers", "smart_list", "missing_audio", "markers"):
        try:
            info["_" + m] = json.loads(eng("query", p, m, "{}"))
        except Exception:
            pass
    s = json.dumps(info, ensure_ascii=False)
    return [{"type": "text", "text": s[:60000]}]


def t_render(a):
    p = project_path(a["project"])
    tmp = tempfile.mkdtemp()
    try:
        frames = a.get("frames")
        scale = str(min(max(float(a.get("scale", 0.5)), 0.05), 2.0))
        if not frames:
            o = os.path.join(tmp, "f.png")
            eng("png", p, o, "--frame", str(a.get("frame", 0)), "--scale", scale)
            return [png_content(o)]
        frames = [float(f) for f in frames][:24]
        ims = []
        for i, f in enumerate(frames):
            o = os.path.join(tmp, f"f{i}.png")
            eng("png", p, o, "--frame", str(f), "--scale", scale)
            ims.append(o)
        try:
            from PIL import Image, ImageDraw
            I = [Image.open(x).convert("RGB") for x in ims]
            cols = min(len(I), int(a.get("columns", 4)))
            w, h = I[0].size
            rows = (len(I) + cols - 1) // cols
            sheet = Image.new("RGB", (w * cols, h * rows), "white")
            d = ImageDraw.Draw(sheet)
            for k, im in enumerate(I):
                x, y = (k % cols) * w, (k // cols) * h
                sheet.paste(im, (x, y)); d.text((x + 6, y + 4), f"f{frames[k]:g}", fill=(220, 0, 0))
            o = os.path.join(tmp, "sheet.png"); sheet.save(o)
            return [png_content(o, 2000)]
        except ImportError:
            return [png_content(x) for x in ims[:6]]
    finally:
        shutil.rmtree(tmp, ignore_errors=True)


def t_methods(a):
    q = (a.get("filter") or "").lower()
    items = {k: v for k, v in METHODS.items() if not q or q in k or q in (v.get("doc") or "").lower()}
    lines = [f"{k}({', '.join(v['args'])})" + (f" — {v['doc']}" if v.get("doc") else "") for k, v in sorted(items.items())]
    return [{"type": "text", "text": f"{len(lines)} أمر:\n" + "\n".join(lines)}]


def t_query(a):
    p = project_path(a["project"])
    out = eng("query", p, a["method"], json.dumps(a.get("args") or {}, ensure_ascii=False))
    return [{"type": "text", "text": out[:80000]}]


def t_edit(a):
    p = project_path(a["project"])
    steps = a.get("steps") or []
    if not isinstance(steps, list) or not steps:
        raise ToolError("steps لازم قائمة مثل [{\"m\":\"bone_set\",\"a\":{...}}]")
    for s in steps:
        if not isinstance(s, dict) or "m" not in s:
            raise ToolError("كل خطوة لازم بيها m (اسم الأمر) و a (المعاملات)")
        s.setdefault("a", {})
    out_p = writable(p, a.get("save_as"))
    with LOCK:
        tmp = tempfile.mkdtemp()
        try:
            sc = os.path.join(tmp, "s.json"); json.dump(steps, open(sc, "w"), ensure_ascii=False)
            res = os.path.join(tmp, "out.risha")
            log_out = eng("run", p, sc, res, timeout=300)
            snapshot(out_p)
            os.makedirs(PROJECTS, exist_ok=True)
            shutil.move(res, out_p)
        finally:
            shutil.rmtree(tmp, ignore_errors=True)
    msg = f"انحفظ: {os.path.basename(out_p)}\n{log_out[-6000:]}"
    content = [{"type": "text", "text": msg}]
    if a.get("preview_frame") is not None:
        content += t_render({"project": os.path.basename(out_p), "frame": a["preview_frame"], "scale": 0.4})
    return content


def t_versions(a):
    base = safe_name(a["project"]).removesuffix(".risha")
    vs = sorted(glob.glob(os.path.join(PROJECTS, ".versions", glob.escape(base) + "@*.risha")), reverse=True)
    if a.get("restore"):
        v = os.path.join(PROJECTS, ".versions", safe_name(a["restore"]))
        if v not in vs:
            raise ToolError("النسخة مو موجودة")
        dst = os.path.join(PROJECTS, base + ".risha")
        snapshot(dst); shutil.copy2(v, dst)
        return [{"type": "text", "text": f"رجعت {base}.risha للنسخة {os.path.basename(v)}"}]
    return [{"type": "text", "text": json.dumps([os.path.basename(v) for v in vs], ensure_ascii=False)}]


def t_import(a):
    url = a.get("url") or ""
    name = a.get("name") or ""
    tmp = tempfile.mkdtemp()
    try:
        if url:
            if not re.match(r"^https?://", url):
                raise ToolError("الرابط لازم http أو https")
            fn = safe_name(name or urllib.request.unquote(url.split("?")[0].rsplit("/", 1)[-1]) or "file")
            src = os.path.join(tmp, fn)
            req = urllib.request.Request(url, headers={"User-Agent": "risha-mcp"})
            with urllib.request.urlopen(req, timeout=120) as r, open(src, "wb") as f:
                n = 0
                while True:
                    b = r.read(1 << 20)
                    if not b: break
                    n += len(b)
                    if n > MAX_IMPORT: raise ToolError("الملف أكبر من 80 ميغا")
                    f.write(b)
        elif a.get("data_base64"):
            fn = safe_name(name or "file")
            src = os.path.join(tmp, fn)
            open(src, "wb").write(base64.b64decode(a["data_base64"]))
        elif name:
            src = os.path.join(PROJECTS, "inbox", safe_name(name))
            if not os.path.isfile(src):
                raise ToolError("ما لگيت الملف بصندوق الوارد. استخدم list_inbox.")
            fn = os.path.basename(src)
        else:
            raise ToolError("انطي url أو name (من صندوق الوارد) أو data_base64")
        out_name = safe_name(a.get("save_as") or fn.rsplit(".", 1)[0]).removesuffix(".risha") + ".risha"
        out = os.path.join(PROJECTS, out_name)
        os.makedirs(PROJECTS, exist_ok=True)
        res = os.path.join(tmp, "o.risha")
        if fn.lower().endswith(".risha"):
            shutil.copy2(src, res)
            r = {"format": "risha"}
        else:
            r = json.loads(eng("import", src, res, timeout=300))
        snapshot(out); shutil.move(res, out)
        return [{"type": "text", "text": json.dumps({"project": out_name, "format": r.get("format"), "notes": r.get("notes", [])}, ensure_ascii=False)[:20000]}]
    finally:
        shutil.rmtree(tmp, ignore_errors=True)


def t_inbox(a):
    d = os.path.join(PROJECTS, "inbox")
    fs = sorted(glob.glob(os.path.join(d, "*")), key=os.path.getmtime, reverse=True) if os.path.isdir(d) else []
    return [{"type": "text", "text": json.dumps([{"name": os.path.basename(f), "kb": os.path.getsize(f) // 1024} for f in fs[:100]], ensure_ascii=False)}]


def t_export(a):
    p = project_path(a["project"])
    fmt = (a.get("format") or "gif").lower()
    base = os.path.basename(p)[:-6]
    tmp = tempfile.mkdtemp()
    try:
        scale = str(min(max(float(a.get("scale", 0.5)), 0.05), 2.0))
        if fmt == "risha":
            o = p
        elif fmt == "png":
            o = os.path.join(tmp, base + ".png"); eng("png", p, o, "--frame", str(a.get("frame", 0)), "--scale", scale)
        elif fmt == "svg":
            o = os.path.join(tmp, base + ".svg"); eng("svg", p, o, "--frame", str(a.get("frame", 0)))
        elif fmt == "gif":
            o = os.path.join(tmp, base + ".gif"); eng("gif", p, o, "--scale", scale, timeout=600)
        elif fmt == "mp4":
            if not shutil.which("ffmpeg"):
                raise ToolError("ffmpeg مو موجود بالسيرفر")
            fr = os.path.join(tmp, "fr"); eng("frames", p, fr, "--scale", scale, timeout=900)
            fps = json.loads(eng("info", p))["fps"]
            o = os.path.join(tmp, base + ".mp4")
            subprocess.run(["ffmpeg", "-loglevel", "error", "-y", "-framerate", str(fps), "-i", os.path.join(fr, "f%05d.png"),
                            "-vf", "pad=ceil(iw/2)*2:ceil(ih/2)*2", "-pix_fmt", "yuv420p", "-c:v", "libx264", "-crf", "20", o], check=True, timeout=900)
        elif fmt in ("moho", "adobe", "blender"):
            ext = {"moho": "moho", "adobe": "zip", "blender": "zip"}[fmt]
            o = os.path.join(tmp, f"{base}-{fmt}.{ext}"); notes = eng("export", p, fmt, o, timeout=600)
        else:
            raise ToolError("format: risha | png | svg | gif | mp4 | moho | adobe | blender")
        name, url = publish(o, a.get("caption") or f"ريشة: {base} ({fmt})", bool(a.get("telegram", True)))
        txt = {"file": name, "download": url, "telegram": bool(a.get("telegram", True))}
        if fmt in ("moho", "adobe", "blender"):
            txt["notes"] = notes.splitlines()[1:40]
        return [{"type": "text", "text": json.dumps(txt, ensure_ascii=False)}]
    finally:
        shutil.rmtree(tmp, ignore_errors=True)


def t_new(a):
    name = safe_name(a["name"]).removesuffix(".risha") + ".risha"
    out = os.path.join(PROJECTS, name)
    if os.path.exists(out) and not a.get("overwrite"):
        raise ToolError("المشروع موجود؛ استخدم overwrite:true أو اسم ثاني")
    base = project_path(a.get("template") or "blank", must=False)
    if not os.path.exists(base):
        # مشروع فارغ: ننطلق من أي مثال ونمسح كل شيء
        ex = sorted(glob.glob(os.path.join(EXAMPLES, "*.risha")))
        if not ex:
            raise ToolError("ماكو قالب")
        steps = [{"m": "exec", "a": {"op": "set_doc", "width": int(a.get("width", 1920)), "height": int(a.get("height", 1080)),
                                     "fps": int(a.get("fps", 24)), "frames": int(a.get("frames", 48)), "name": name[:-6]}}]
        tmp = tempfile.mkdtemp()
        try:
            # نبني مشروعاً فارغاً عبر أوامر المحرك
            sc = os.path.join(tmp, "s.json")
            lay = json.loads(eng("query", ex[0], "layers", "{}"))
            ids = [l["id"] for l in (lay if isinstance(lay, list) else lay.get("layers", []))]
            st = [{"m": "exec", "a": {"op": "remove_layer", "id": i}} for i in ids] + steps
            json.dump(st, open(sc, "w")); eng("run", ex[0], sc, out)
        finally:
            shutil.rmtree(tmp, ignore_errors=True)
    else:
        shutil.copy2(base, out)
    return [{"type": "text", "text": f"انعمل المشروع {name}"}]


TOOLS = [
    ("list_projects", "يعرض مشاريع ريشة على السيرفر (مشاريعك والأمثلة الجاهزة). Lists Risha projects and bundled examples.",
     {"filter": {"type": "string", "description": "جزء من الاسم"}}, [], t_list_projects),
    ("project_info", "معلومات المشروع: الأبعاد، الإطارات، الطبقات، العظام وشجرتها، عصي التحكم، العظام الذكية، الصوت الناقص.",
     {"project": {"type": "string"}}, ["project"], t_info),
    ("render", "يرسم إطاراً (أو عدة إطارات كلوحة واحدة) بمحرك ريشة الحقيقي ويرجع صورة. استخدمه لتشوف نتيجة أي تعديل.",
     {"project": {"type": "string"}, "frame": {"type": "number"}, "frames": {"type": "array", "items": {"type": "number"}, "description": "حتى 24 إطار كلوحة"},
      "scale": {"type": "number", "description": "0.05–2، الافتراضي 0.5"}, "columns": {"type": "integer"}}, ["project"], t_render),
    ("engine_methods", "دليل كل أوامر محرك ريشة (أكثر من 230) وأسماء معاملاتها، مقروء من كود المحرك. فلتر بكلمة مثل bone أو key أو layer.",
     {"filter": {"type": "string"}}, [], t_methods),
    ("query", "ينفذ أمر قراءة من المحرك بدون حفظ (مثل layers، bones، skeleton_tree، strokes، controllers، bone_world، frames).",
     {"project": {"type": "string"}, "method": {"type": "string"}, "args": {"type": "object"}}, ["project", "method"], t_query),
    ("edit", "ينفذ أوامر المحرك بالتسلسل ويحفظ المشروع (مع نسخة قبل التعديل). steps مثل [{\"m\":\"apply_preset\",\"a\":{...}}]. "
             "تعديل مثال جاهز ينحفظ كمشروع جديد بنفس الاسم. preview_frame يرجع صورة بعد التعديل.",
     {"project": {"type": "string"}, "steps": {"type": "array", "items": {"type": "object"}}, "save_as": {"type": "string"},
      "preview_frame": {"type": "number"}}, ["project", "steps"], t_edit),
    ("versions", "يعرض النسخ المحفوظة قبل كل تعديل، أو يرجع لنسخة (restore).",
     {"project": {"type": "string"}, "restore": {"type": "string"}}, ["project"], t_versions),
    ("import_file", "يستورد ملفاً (موهو، Spine، DragonBones، Lottie، SVG، Synfig، OpenRaster، GIF، صور، zip، ريشة) إلى مشروع ريشة: من رابط url، أو من صندوق الوارد (الملفات الي تدزها لبوت ريشة بتلجرام) name، أو data_base64.",
     {"url": {"type": "string"}, "name": {"type": "string"}, "data_base64": {"type": "string"}, "save_as": {"type": "string"}}, [], t_import),
    ("list_inbox", "الملفات الي وصلت لبوت ريشة بتلجرام وجاهزة للاستيراد.", {}, [], t_inbox),
    ("export", "يصدّر المشروع: risha | png | svg | gif | mp4 | moho | adobe | blender. يرجع رابط تنزيل، ويدز الملف لتلجرام (telegram=true افتراضياً) حتى تفتحه بتطبيق ريشة.",
     {"project": {"type": "string"}, "format": {"type": "string"}, "scale": {"type": "number"}, "frame": {"type": "number"},
      "telegram": {"type": "boolean"}, "caption": {"type": "string"}}, ["project"], t_export),
    ("new_project", "ينشئ مشروعاً جديداً فارغاً (أو نسخة من مثال template).",
     {"name": {"type": "string"}, "template": {"type": "string"}, "width": {"type": "integer"}, "height": {"type": "integer"},
      "fps": {"type": "integer"}, "frames": {"type": "integer"}, "overwrite": {"type": "boolean"}}, ["name"], t_new),
]
TOOL_MAP = {t[0]: t for t in TOOLS}

INSTRUCTIONS = """هذا محرك ريشة (Risha) للرسم والتحريك ثنائي الأبعاد بالعظام، نفس النواة (Rust) الي بتطبيق ريشة للأندرويد.
طريقة الشغل: list_projects ← project_info ← engine_methods (لمعرفة الأوامر ومعاملاتها) ← edit (تعديل وحفظ) ← render (شوف النتيجة دائماً بعد التعديل) ← export (يوصل لتلجرام).
الزوايا بالدرجات، والإحداثيات بالبكسل على لوحة المشروع. التعديل يحفظ نسخة قبله؛ versions ترجعها.
المستخدم يتكلم عربي عراقي؛ جاوبه بالعربي."""


def handle_rpc(msg):
    mid = msg.get("id")
    m = msg.get("method", "")
    p = msg.get("params") or {}
    if mid is None:
        return None  # إشعار
    def ok(r): return {"jsonrpc": "2.0", "id": mid, "result": r}
    def err(c, t): return {"jsonrpc": "2.0", "id": mid, "error": {"code": c, "message": t}}
    if m == "initialize":
        pv = p.get("protocolVersion")
        return ok({"protocolVersion": pv if pv in PROTOCOLS else PROTOCOLS[0],
                   "capabilities": {"tools": {"listChanged": False}},
                   "serverInfo": {"name": "risha", "title": "ريشة — محرك التحريك", "version": "1.0"},
                   "instructions": INSTRUCTIONS})
    if m == "ping":
        return ok({})
    if m == "tools/list":
        return ok({"tools": [{"name": n, "description": d, "inputSchema": {"type": "object", "properties": props, "required": req}}
                             for n, d, props, req, _ in TOOLS]})
    if m == "tools/call":
        t = TOOL_MAP.get(p.get("name"))
        if not t:
            return err(-32602, "unknown tool")
        args = p.get("arguments") or {}
        t0 = time.time()
        try:
            content = t[4](args)
            log("tool", t[0], "ok", f"{time.time() - t0:.1f}s")
            return ok({"content": content, "isError": False})
        except (ToolError, KeyError, ValueError, subprocess.TimeoutExpired, OSError, subprocess.CalledProcessError) as e:
            log("tool", t[0], "err", type(e).__name__)
            text = str(e) if isinstance(e, ToolError) else f"{type(e).__name__}: {e}"
            return ok({"content": [{"type": "text", "text": text[:3000]}], "isError": True})
    if m in ("resources/list", "prompts/list"):
        return ok({m.split("/")[0]: []})
    return err(-32601, "method not found")


# ---- تسجيل دخول تلقائي (OAuth 2.1 + PKCE + تسجيل عميل) ----
# تطبيق Claude يصر يسوي «تسجيل دخول» للموصلات. الحماية الحقيقية هي الرمز السري بالرابط،
# فالتسجيل يوافق تلقائياً بس لعناوين رجوع Claude الرسمية، وكل نقاطه تحت المسار السري.
# مطفي افتراضياً: الرمز السري بالرابط هو الحماية، وتسجيل الدخول يحتاج متصفح والنفق المجاني يحط صفحة تحذير للمتصفحات.
SIGN_IN = os.environ.get("RISHA_MCP_SIGNIN", "") == "1"
OAUTH_CODES = {}
OAUTH_LOCK = threading.Lock()
REDIRECT_OK = re.compile(r"^https://([a-z0-9-]+\.)*(claude\.ai|claude\.com|anthropic\.com)(/|$)")


def access_token():
    return hmac.new(token().encode(), b"risha-mcp-access", hashlib.sha256).hexdigest()


def refresh_token():
    return hmac.new(token().encode(), b"risha-mcp-refresh", hashlib.sha256).hexdigest()


class H(BaseHTTPRequestHandler):
    def base(self):
        # العنوان العام الحقيقي (رابط النفق) أولاً، حتى روابط تسجيل الدخول ما تأشر لداخل السيرفر
        try:
            pub = open(os.path.join(ROOT, "mcp_public")).read().strip().rstrip("/")
            if pub.startswith("https://"):
                return pub
        except OSError:
            pass
        host = self.headers.get("X-Forwarded-Host") or self.headers.get("Host") or ""
        return "https://" + host

    def send_json(self, code, obj, extra=None):
        b = json.dumps(obj).encode()
        self.send_response(code)
        self.send_header("Content-Type", "application/json")
        self.send_header("Cache-Control", "no-store")
        self.send_header("Access-Control-Allow-Origin", "*")
        for k, v in (extra or {}).items():
            self.send_header(k, v)
        self.send_header("Content-Length", str(len(b)))
        self.end_headers(); self.wfile.write(b)

    def oauth_meta(self):
        """وثائق الاكتشاف؛ تنطلب بس بمسار فيه الرمز السري (RFC 8414 / RFC 9728)"""
        path = self.path.split("?")[0]
        tk = token()
        if not SIGN_IN or len(tk) < 20 or not path.startswith("/.well-known/"):
            return False
        b = self.base(); root = f"{b}/{tk}"
        if path in (f"/.well-known/oauth-protected-resource/{tk}/mcp", f"/.well-known/oauth-protected-resource/{tk}"):
            self.send_json(200, {"resource": f"{root}/mcp", "authorization_servers": [root], "bearer_methods_supported": ["header"]})
            return True
        if path in (f"/.well-known/oauth-authorization-server/{tk}", f"/.well-known/openid-configuration/{tk}"):
            self.send_json(200, {"issuer": root, "authorization_endpoint": f"{root}/authorize", "token_endpoint": f"{root}/token",
                                 "registration_endpoint": f"{root}/register", "response_types_supported": ["code"],
                                 "grant_types_supported": ["authorization_code", "refresh_token"],
                                 "code_challenge_methods_supported": ["S256"], "token_endpoint_auth_methods_supported": ["none"],
                                 "scopes_supported": ["risha"]})
            return True
        return False

    def oauth_authorize(self):
        q = dict(urllib.parse.parse_qsl(self.path.split("?", 1)[1] if "?" in self.path else ""))
        ru = q.get("redirect_uri", "")
        if not REDIRECT_OK.match(ru) or q.get("response_type") != "code":
            self.send_json(400, {"error": "invalid_request"}); return
        code = base64.urlsafe_b64encode(os.urandom(24)).decode().rstrip("=")
        with OAUTH_LOCK:
            now = time.time()
            for k in [k for k, v in OAUTH_CODES.items() if v["exp"] < now]:
                OAUTH_CODES.pop(k, None)
            OAUTH_CODES[code] = {"exp": now + 600, "ch": q.get("code_challenge", ""), "ru": ru, "scope": q.get("scope", "")}
        sep = "&" if "?" in ru else "?"
        loc = ru + sep + urllib.parse.urlencode({"code": code, **({"state": q["state"]} if "state" in q else {})})
        log("oauth", "authorize ok")
        self.send_response(302); self.send_header("Location", loc); self.send_header("Content-Length", "0"); self.end_headers()

    def oauth_token(self, raw):
        ct = self.headers.get("Content-Type") or ""
        try:
            f = json.loads(raw) if "json" in ct else dict(urllib.parse.parse_qsl(raw.decode()))
        except Exception:
            self.send_json(400, {"error": "invalid_request"}); return
        gt = f.get("grant_type")
        scope = "risha"
        self._rpc = "token[" + ",".join(sorted(k[:24] for k in f)) + "]"  # أسماء الحقول بس، بدون قيمها
        if gt == "authorization_code":
            with OAUTH_LOCK:
                c = OAUTH_CODES.pop(f.get("code", ""), None)
            if not c or c["exp"] < time.time():
                self.send_json(400, {"error": "invalid_grant"}); return
            scope = c["scope"]
            if c["ch"]:
                v = f.get("code_verifier", "")
                calc = base64.urlsafe_b64encode(hashlib.sha256(v.encode()).digest()).decode().rstrip("=")
                if not hmac.compare_digest(calc, c["ch"]):
                    self.send_json(400, {"error": "invalid_grant"}); return
        elif gt == "refresh_token":
            if not hmac.compare_digest(f.get("refresh_token", ""), refresh_token()):
                self.send_json(400, {"error": "invalid_grant"}); return
        else:
            self.send_json(400, {"error": "unsupported_grant_type"}); return
        log("oauth", "token issued", gt)
        out = {"access_token": access_token(), "token_type": "Bearer", "expires_in": 30 * 24 * 3600,
               "refresh_token": refresh_token()}
        if scope:
            out["scope"] = scope  # نفس الي طلبه العميل، لا أكثر
        self.send_json(200, out)

    def oauth_register(self, raw):
        try:
            r = json.loads(raw or b"{}")
        except Exception:
            r = {}
        self._rpc = "register[%s]" % str(r.get("token_endpoint_auth_method", "-"))[:24]
        uris = [u for u in (r.get("redirect_uris") or []) if isinstance(u, str)]
        if not uris or not all(REDIRECT_OK.match(u) for u in uris):
            self.send_json(400, {"error": "invalid_redirect_uri"}); return
        cid = "risha-" + base64.urlsafe_b64encode(os.urandom(12)).decode().rstrip("=")
        self.send_json(201, {"client_id": cid, "client_id_issued_at": int(time.time()), "redirect_uris": uris,
                             "grant_types": ["authorization_code", "refresh_token"], "response_types": ["code"],
                             "token_endpoint_auth_method": "none", "client_name": r.get("client_name", "Claude")})

    server_version = "risha-mcp"

    def log_message(self, *a):
        pass

    def log_request(self, code="-", size="-"):
        # سجل وصول مختصر للتشخيص: الرمز السري ينخفي دائماً
        try:
            tk = token()
            path = self.path.replace(tk, "<T>") if len(tk) >= 20 else self.path
            ua = (self.headers.get("User-Agent") or "")[:60] if self.headers else ""
            with open(os.path.join(ROOT, "mcp_access.log"), "a") as f:
                h = self.headers
                extra = ""
                if h:
                    extra = (f" auth={'yes' if h.get('Authorization') else 'no'} pv={h.get('MCP-Protocol-Version') or '-'}"
                             f" sid={'yes' if h.get('Mcp-Session-Id') else 'no'} acc={(h.get('Accept') or '-')[:40]}")
                hk = "local" if (h and (h.get("Host") or "").startswith(("127.", "localhost"))) else "public"
                f.write(f"{time.strftime('%m-%d %H:%M:%S')} {self.command} {path[:120]} {code} m={getattr(self, '_rpc', '-')} host={hk} ua={ua}{extra}\n")
        except Exception:
            pass

    def authed(self):
        tk = token()
        parts = self.path.split("?")[0].split("/")
        if len(tk) < 20 or len(parts) < 3 or not hmac.compare_digest(parts[1], tk):
            self.send_error(404); return None
        return "/" + "/".join(parts[2:])

    def do_OPTIONS(self):
        self.send_response(204)
        self.send_header("Access-Control-Allow-Origin", "*")
        self.send_header("Access-Control-Allow-Methods", "GET, POST, OPTIONS")
        self.send_header("Access-Control-Allow-Headers", "*")
        self.send_header("Content-Length", "0"); self.end_headers()

    def do_GET(self):
        if self.oauth_meta(): return
        rest = self.authed()
        if rest is None: return
        if rest.split("?")[0] == "/authorize":
            self.oauth_authorize(); return
        if rest.startswith("/files/"):
            n = urllib.request.unquote(rest[7:])
            f = os.path.join(FILES, os.path.basename(n))
            if not os.path.isfile(f):
                self.send_error(404); return
            b = open(f, "rb").read()
            self.send_response(200)
            self.send_header("Content-Type", "application/octet-stream")
            self.send_header("Content-Disposition", f"attachment; filename*=UTF-8''{urllib.request.quote(os.path.basename(n))}")
            self.send_header("Content-Length", str(len(b))); self.end_headers(); self.wfile.write(b)
            return
        if rest == "/health":
            b = b'{"ok":true}'
            self.send_response(200); self.send_header("Content-Type", "application/json"); self.send_header("Content-Length", str(len(b))); self.end_headers(); self.wfile.write(b)
            return
        self.send_response(405); self.send_header("Allow", "POST"); self.send_header("Content-Length", "0"); self.end_headers()

    def do_DELETE(self):
        if self.authed() is None: return
        self.send_response(405); self.send_header("Content-Length", "0"); self.end_headers()

    def do_POST(self):
        rest = self.authed()
        if rest is None: return
        rest = rest.split("?")[0]
        if rest in ("/token", "/register"):
            raw = self.rfile.read(min(int(self.headers.get("Content-Length") or 0), 65536))
            (self.oauth_token if rest == "/token" else self.oauth_register)(raw); return
        if rest not in ("/mcp", "/mcp/"):
            self.send_error(404); return
        auth = self.headers.get("Authorization") or ""
        # من برّا (عبر النفق) لازم تسجيل دخول: بدون رمز نرجّع 401 حتى Claude يبدي خطوات الدخول
        local = (self.headers.get("Host") or "").split(":")[0] in ("127.0.0.1", "localhost")
        from_outside = not local or bool(self.headers.get("Cf-Connecting-IP") or self.headers.get("X-Forwarded-For"))
        bad = auth.startswith("Bearer ") and not hmac.compare_digest(auth[7:].strip(), access_token())
        if SIGN_IN and (bad or (from_outside and not auth.startswith("Bearer "))):
            meta = f"{self.base()}/.well-known/oauth-protected-resource/{token()}/mcp"
            self.send_json(401, {"error": "invalid_token"}, {"WWW-Authenticate": f'Bearer resource_metadata="{meta}"'}); return
        n = int(self.headers.get("Content-Length") or 0)
        if n > 120 * 1024 * 1024:
            self.send_error(413); return
        try:
            body = json.loads(self.rfile.read(n) or b"null")
        except Exception:
            out = {"jsonrpc": "2.0", "id": None, "error": {"code": -32700, "message": "parse error"}}
        else:
            if isinstance(body, list):
                out = [r for r in (handle_rpc(x) for x in body) if r is not None] or None
            elif isinstance(body, dict):
                self._rpc = str(body.get("method", "-"))[:40]
                out = handle_rpc(body)
            else:
                out = {"jsonrpc": "2.0", "id": None, "error": {"code": -32600, "message": "invalid request"}}
        if out is None:
            self.send_response(202); self.send_header("Content-Length", "0"); self.end_headers(); return
        b = json.dumps(out, ensure_ascii=False).encode()
        self.send_response(200)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(b)))
        self.end_headers(); self.wfile.write(b)


def main():
    if len(sys.argv) > 1 and sys.argv[1] == "selftest":
        # فحص محلي بدون شبكة: initialize + tools/list + أدوات حقيقية على أول مثال
        print(json.dumps(handle_rpc({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {"protocolVersion": "2025-06-18"}}))[:200])
        tl = handle_rpc({"jsonrpc": "2.0", "id": 2, "method": "tools/list"})["result"]["tools"]
        print("tools:", [t["name"] for t in tl])
        ex = sorted(glob.glob(os.path.join(EXAMPLES, "*.risha")))
        if ex:
            n = os.path.basename(ex[0])
            for name, args in (("project_info", {"project": n}), ("render", {"project": n, "frame": 0, "scale": 0.2}),
                               ("render", {"project": n, "frames": [0, 4, 8], "scale": 0.15}), ("engine_methods", {"filter": "bone"}),
                               ("edit", {"project": n, "steps": [{"m": "exec", "a": {"op": "set_doc", "frames": 30}}], "save_as": "selftest"}),
                               ("versions", {"project": "selftest"}), ("export", {"project": "selftest", "format": "gif", "scale": 0.15, "telegram": False})):
                r = handle_rpc({"jsonrpc": "2.0", "id": 3, "method": "tools/call", "params": {"name": name, "arguments": args}})["result"]
                c = r["content"][0]
                print(name, "ERR" if r["isError"] else "OK", c["type"], (c.get("text") or "")[:120].replace("\n", " ") if c["type"] == "text" else len(c["data"]))
            for f in glob.glob(os.path.join(PROJECTS, "selftest*")):
                os.remove(f)
        return
    if len(token()) < 20:
        sys.exit("mcp_token missing")
    os.makedirs(PROJECTS, exist_ok=True)
    srv = ThreadingHTTPServer(("127.0.0.1", PORT), H)
    log("risha-mcp on 127.0.0.1:%d, %d tools, %d engine methods" % (PORT, len(TOOLS), len(METHODS)))
    srv.serve_forever()


if __name__ == "__main__":
    main()
