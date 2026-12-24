#!/usr/bin/env python3
"""بوت ريشة على تيليجرام — يرسم بمحرك ريشة نفسه (أداة risha المبنية من نواة Rust).

لا يحتاج مكتبات خارجية. المفتاح يُقرأ من متغير البيئة RISHA_BOT_TOKEN فقط (لا يُكتب بأي ملف بالمستودع).
الأوامر:
  /start            تعريف
  /examples         قائمة الأمثلة المخزونة
  /ex رقم [png|gif|mp4] [حركة]   رسم مثال
  /anims رقم        حركات المثال
  /status           حالة البوت والمحرك
  إرسال ملف .risha  يرسمه ويرجع معاينة + GIF
"""
import base64, json, os, shutil, subprocess, sys, tempfile, threading, time, urllib.parse, urllib.request, uuid
import risha_agents

TOKEN = os.environ.get("RISHA_BOT_TOKEN", "").strip()
ROOT = os.path.dirname(os.path.abspath(__file__))
ENGINE = os.environ.get("RISHA_ENGINE", os.path.join(ROOT, "risha"))
EXAMPLES = os.environ.get("RISHA_EXAMPLES", os.path.join(ROOT, "examples"))
API = f"https://api.telegram.org/bot{TOKEN}"
FILE_API = f"https://api.telegram.org/file/bot{TOKEN}"
MAX_FILE = 20 * 1024 * 1024
RATE_SECONDS = 6
STARTED = time.time()
OWNER_FILE = os.path.join(ROOT, "owner")
OUTBOX = os.path.join(ROOT, "outbox")


def owner():
    try:
        return int(open(OWNER_FILE).read().strip())
    except Exception:
        return None


def set_owner(chat):
    if owner() is None:
        with open(OWNER_FILE, "w") as f:
            f.write(str(chat))
        return True
    return False


def outbox_loop():
    """يرسل لصاحب البوت كل ملف ينحط بمجلد outbox (نتائج الاستوديو: صور، فيديو، مشاريع)، والتعليق من ملف ‎.txt‎ بنفس الاسم."""
    import threading
    def run():
        while True:
            try:
                o = owner()
                if o and os.path.isdir(OUTBOX):
                    for name in sorted(os.listdir(OUTBOX)):
                        p = os.path.join(OUTBOX, name)
                        if name.endswith(".txt") or not os.path.isfile(p):
                            continue
                        if time.time() - os.path.getmtime(p) < 3:
                            continue
                        cap_p = os.path.splitext(p)[0] + ".txt"
                        cap = open(cap_p, encoding="utf-8").read().strip()[:1000] if os.path.exists(cap_p) else ""
                        ext = name.lower().rsplit(".", 1)[-1]
                        kind = "photo" if ext in ("png", "jpg", "jpeg") else "video" if ext in ("mp4", "webm") else "animation" if ext == "gif" else "document"
                        try:
                            send_file(o, kind, p, cap)
                        except Exception as e:
                            log("outbox send failed", name, type(e).__name__)
                            if kind == "photo":
                                send_file(o, "document", p, cap)
                        os.remove(p)
                        if os.path.exists(cap_p):
                            os.remove(cap_p)
                    for name in os.listdir(OUTBOX):
                        if name.endswith(".txt") and not any(f != name and f.startswith(name[:-4] + ".") for f in os.listdir(OUTBOX)):
                            p = os.path.join(OUTBOX, name)
                            if time.time() - os.path.getmtime(p) > 3:
                                send(o, open(p, encoding="utf-8").read().strip()[:4000]); os.remove(p)
            except Exception as e:
                log("outbox error", type(e).__name__)
            time.sleep(8)
    threading.Thread(target=run, daemon=True).start()
_last = {}


def log(*a):
    print(time.strftime("%H:%M:%S"), *a, flush=True)


def call(method, params=None, files=None, timeout=70):
    url = f"{API}/{method}"
    if files:
        boundary = uuid.uuid4().hex
        body = b""
        for k, v in (params or {}).items():
            body += f"--{boundary}\r\nContent-Disposition: form-data; name=\"{k}\"\r\n\r\n{v}\r\n".encode()
        for k, (name, data) in files.items():
            body += f"--{boundary}\r\nContent-Disposition: form-data; name=\"{k}\"; filename=\"{name}\"\r\nContent-Type: application/octet-stream\r\n\r\n".encode() + data + b"\r\n"
        body += f"--{boundary}--\r\n".encode()
        req = urllib.request.Request(url, data=body, headers={"Content-Type": f"multipart/form-data; boundary={boundary}"})
    else:
        req = urllib.request.Request(url, data=urllib.parse.urlencode(params or {}).encode())
    with urllib.request.urlopen(req, timeout=timeout) as r:
        return json.loads(r.read().decode())


def send(chat, text):
    try:
        call("sendMessage", {"chat_id": chat, "text": text})
    except Exception as e:
        log("send failed", type(e).__name__)


def send_file(chat, kind, path, caption=""):
    field = {"photo": "photo", "animation": "animation", "video": "video", "document": "document"}[kind]
    method = {"photo": "sendPhoto", "animation": "sendAnimation", "video": "sendVideo", "document": "sendDocument"}[kind]
    with open(path, "rb") as f:
        call(method, {"chat_id": chat, "caption": caption}, {field: (os.path.basename(path), f.read())}, timeout=180)


def engine(*args, timeout=240):
    r = subprocess.run([ENGINE, *args], capture_output=True, text=True, timeout=timeout)
    if r.returncode != 0:
        raise RuntimeError(r.stderr.strip() or "engine failed")
    return r.stdout.strip()


def examples():
    idx = os.path.join(EXAMPLES, "index.json")
    if not os.path.exists(idx):
        return []
    d = json.load(open(idx, encoding="utf-8"))
    return d if isinstance(d, list) else d.get("examples", [])


def ex_path(e):
    return os.path.join(EXAMPLES, e.get("file") or e.get("path") or "")


def anim_range(info, name):
    meta = info.get("meta", {})
    r = meta.get(f"anim.{name}")
    if not r:
        return None
    a, b = r.split("-")
    return int(a), int(b) + 1


def render(chat, path, fmt="gif", anim=None, title=""):
    info = json.loads(engine("info", path))
    frames, fps = info["frames"], info["fps"]
    a, b = 0, min(frames, fps * 8)
    if anim:
        rr = anim_range(info, anim)
        if not rr:
            names = [k[5:] for k in info.get("meta", {}) if k.startswith("anim.")]
            send(chat, "ما لكيت هالحركة. الحركات: " + ("، ".join(names) or "ما بيه حركات مسمّاة"))
            return
        a, b = rr
    big = max(info["width"], info["height"])
    scale = min(1.0, (720 if fmt == "mp4" else 480) / big)
    tmp = tempfile.mkdtemp(prefix="risha-")
    try:
        cap = f"{title or info['name']} — رُسم بمحرك ريشة ({b - a} إطار، {fps} إطار/ث)"
        if fmt == "png":
            out = os.path.join(tmp, "frame.png")
            engine("png", path, out, "--frame", str(a + (b - a) // 2), "--scale", f"{min(1.0, 1280 / big):.3f}")
            send_file(chat, "photo", out, cap)
        elif fmt == "mp4" and shutil.which("ffmpeg"):
            d = os.path.join(tmp, "fr")
            engine("frames", path, d, "--from", str(a), "--to", str(b), "--scale", f"{scale:.3f}", timeout=600)
            out = os.path.join(tmp, "out.mp4")
            subprocess.run(["ffmpeg", "-loglevel", "error", "-y", "-framerate", str(fps), "-i", os.path.join(d, "f%05d.png"),
                            "-vf", "pad=ceil(iw/2)*2:ceil(ih/2)*2", "-c:v", "libx264", "-pix_fmt", "yuv420p", out], check=True, timeout=600)
            send_file(chat, "video", out, cap)
        else:
            out = os.path.join(tmp, "out.gif")
            engine("gif", path, out, "--from", str(a), "--to", str(b), "--scale", f"{scale:.3f}", timeout=600)
            send_file(chat, "animation", out, cap)
    finally:
        shutil.rmtree(tmp, ignore_errors=True)


HELP = ("أهلاً، هذا بوت ريشة 🪶\n"
        "كل شي يطلع منه مرسوم بمحرك ريشة نفسه اللي بالتطبيق.\n\n"
        "/examples — الأمثلة المخزونة\n"
        "/ex رقم — رسم مثال كـGIF\n"
        "/ex رقم mp4 — فيديو\n"
        "/ex رقم png — صورة\n"
        "/ex رقم gif walk — حركة معيّنة\n"
        "/anims رقم — حركات المثال\n"
        "/status — حالة البوت\n"
        "/app — رمز ربط تطبيق ريشة بفريق الوكلاء (لصاحب البوت)\n"
        "دزلي ملف ‎.risha‎ ويا تعليق (مثلاً: خلي الشخصية تمشي 5 ثواني) وفريق الوكلاء يحركه.\n"
        "وتكدر تدزلي ملف ‎.risha‎ من التطبيق وأرسمه إلك.")


def handle(msg):
    chat = msg["chat"]["id"]
    text = (msg.get("text") or "").strip()
    now = time.time()
    if now - _last.get(chat, 0) < RATE_SECONDS and (text.startswith("/ex") or "document" in msg):
        send(chat, "لحظة، دا أرسم الطلب اللي قبله.")
        return
    if text.startswith("/start") or text.startswith("/help"):
        if set_owner(chat):
            send(chat, "تم ✅ صرت صاحب بوت ريشة. كل نتيجة يسويها الاستوديو (صور، فيديو، مشاريع) توصلك هنا.")
        send(chat, HELP)
    elif text.startswith("/examples"):
        ex = examples()
        lines = [f"{i + 1}. {e.get('title', e.get('file'))} — {e.get('license', '')}" for i, e in enumerate(ex)]
        send(chat, "أمثلة ريشة:\n" + "\n".join(lines) + "\n\nاكتب /ex والرقم.")
    elif text.startswith("/anims"):
        parts = text.split()
        ex = examples()
        try:
            e = ex[int(parts[1]) - 1]
        except Exception:
            send(chat, "اكتب: /anims رقم")
            return
        info = json.loads(engine("info", ex_path(e)))
        names = [f"{k[5:]} ({v})" for k, v in info.get("meta", {}).items() if k.startswith("anim.")]
        send(chat, "الحركات: " + ("، ".join(names) or "حركة وحدة متصلة"))
    elif text.startswith("/ex"):
        parts = text.split()
        ex = examples()
        try:
            e = ex[int(parts[1]) - 1]
        except Exception:
            send(chat, "اكتب: /ex رقم (شوف /examples)")
            return
        fmt = parts[2].lower() if len(parts) > 2 and parts[2].lower() in ("gif", "mp4", "png") else "gif"
        anim = parts[3] if len(parts) > 3 else (parts[2] if len(parts) > 2 and parts[2].lower() not in ("gif", "mp4", "png") else None)
        _last[chat] = now
        send(chat, "دا أرسم...")
        try:
            render(chat, ex_path(e), fmt, anim, e.get("title", ""))
        except Exception as err:
            send(chat, f"صار خطأ بالرسم: {str(err)[:200]}")
    elif text.startswith("/app"):
        if chat != owner():
            send(chat, "هذا الأمر لصاحب البوت بس.")
            return
        try:
            link = open(os.path.join(ROOT, "link")).read().strip()
        except OSError:
            send(chat, "رابط السيرفر الآمن مو جاهز بعد.")
            return
        code = risha_agents.new_pair_code()
        blob = base64.urlsafe_b64encode(json.dumps({"u": link, "c": code}).encode()).decode().rstrip("=")
        send(chat, "انسخ هالرمز كامل والصقه بتطبيق ريشة ← غرفة الوكلاء ← ربط. يشتغل مرة وحدة خلال 15 دقيقة:")
        send(chat, "risha-pair:" + blob)
    elif "document" in msg and (msg.get("caption") or "").strip():
        doc = msg["document"]
        if not doc.get("file_name", "").lower().endswith(".risha") or doc.get("file_size", 0) > MAX_FILE:
            send(chat, "دزلي ملف ‎.risha‎ أصغر من 20 ميغا.")
            return
        _last[chat] = now
        req = msg["caption"].strip()
        send(chat, f"فريق الوكلاء استلم: «{req}»")

        def team():
            tmp = tempfile.mkdtemp(prefix="risha-team-")
            try:
                fp = call("getFile", {"file_id": doc["file_id"]})["result"]["file_path"]
                src, out = os.path.join(tmp, "in.risha"), os.path.join(tmp, doc["file_name"].rsplit(".", 1)[0] + "-وكلاء.risha")
                with urllib.request.urlopen(f"{FILE_API}/{fp}", timeout=120) as r, open(src, "wb") as f:
                    f.write(r.read())
                lines = []
                s = risha_agents.run_team(src, req, out, lambda a, t: lines.append(f"【{risha_agents.AGENTS.get(a, a)}】 {t}"))
                send(chat, "\n\n".join(lines)[:4000])
                if s["changed"]:
                    render(chat, out, "gif")
                    send_file(chat, "document", out, "المشروع بعد شغل الفريق — افتحه بريشة")
            except Exception as err:
                send(chat, "الفريق ما كمل: " + (str(err)[:200] if isinstance(err, risha_agents.TeamError) else type(err).__name__))
            finally:
                shutil.rmtree(tmp, ignore_errors=True)
        threading.Thread(target=team, daemon=True).start()
    elif "document" in msg:
        doc = msg["document"]
        name = doc.get("file_name", "")
        if not name.lower().endswith(".risha"):
            # أي ملف ثاني (موهو، Lottie، صور، zip...) ينحفظ بصندوق الوارد حتى Claude يستورده عبر موصل ريشة
            if chat != owner() or doc.get("file_size", 0) > MAX_FILE:
                send(chat, "دزلي ملف ‎.risha‎ من تطبيق ريشة.")
                return
            try:
                inbox = os.path.join(ROOT, "projects", "inbox")
                os.makedirs(inbox, exist_ok=True)
                fp = call("getFile", {"file_id": doc["file_id"]})["result"]["file_path"]
                safe = os.path.basename(name).replace("/", "_") or "file"
                with urllib.request.urlopen(f"{FILE_API}/{fp}", timeout=120) as r, open(os.path.join(inbox, safe), "wb") as f:
                    f.write(r.read())
                send(chat, f"حفظت «{safe}» بصندوق الوارد. كول لـClaude: استورد {safe}")
            except Exception as err:
                send(chat, "ما كدرت أحفظ الملف: " + type(err).__name__)
            return
        if doc.get("file_size", 0) > MAX_FILE:
            send(chat, "الملف أكبر من 20 ميغا.")
            return
        _last[chat] = now
        send(chat, "استلمت المشروع، دا أرسمه...")
        tmp = tempfile.mkdtemp(prefix="risha-in-")
        try:
            fp = call("getFile", {"file_id": doc["file_id"]})["result"]["file_path"]
            p = os.path.join(tmp, "in.risha")
            with urllib.request.urlopen(f"{FILE_API}/{fp}", timeout=120) as r, open(p, "wb") as f:
                f.write(r.read())
            info = json.loads(engine("info", p))
            send(chat, f"«{info['name']}»: {info['width']}×{info['height']}، {info['frames']} إطار، {info['layers']} طبقة، {info['bones']} عظمة"
                       + (f"\nتحذيرات: {'; '.join(info['warnings'])}" if info["warnings"] else ""))
            render(chat, p, "png")
            if info["frames"] > 1:
                render(chat, p, "gif")
        except Exception as err:
            send(chat, f"ما كدرت أفتح المشروع: {str(err)[:200]}")
        finally:
            shutil.rmtree(tmp, ignore_errors=True)
    elif text.startswith("/status"):
        up = int(time.time() - STARTED)
        ok = os.access(ENGINE, os.X_OK)
        send(chat, f"البوت شغال من {up // 3600} ساعة و{up % 3600 // 60} دقيقة.\nالمحرك: {'جاهز' if ok else 'مو موجود'}\n"
                   f"الأمثلة: {len(examples())}\nالفيديو: {'ffmpeg موجود' if shutil.which('ffmpeg') else 'GIF فقط'}")
    elif text:
        send(chat, "ما فهمت الأمر. اكتب /help")


def main():
    if not TOKEN:
        sys.exit("RISHA_BOT_TOKEN is not set")
    if len(sys.argv) > 1 and sys.argv[1] == "--check":
        me = call("getMe")
        print("bot ok:", me.get("ok"), "@" + me["result"].get("username", "?"))
        return
    call("setMyCommands", {"commands": json.dumps([
        {"command": "examples", "description": "أمثلة ريشة"},
        {"command": "ex", "description": "ارسم مثال: /ex رقم [gif|mp4|png]"},
        {"command": "anims", "description": "حركات مثال"},
        {"command": "status", "description": "حالة البوت"},
        {"command": "help", "description": "المساعدة"}], ensure_ascii=False)})
    os.makedirs(OUTBOX, exist_ok=True)
    outbox_loop()
    offset = 0
    log("risha bot started")
    while True:
        try:
            r = call("getUpdates", {"offset": offset, "timeout": 50}, timeout=70)
            for u in r.get("result", []):
                offset = u["update_id"] + 1
                m = u.get("message") or u.get("channel_post")
                if m:
                    try:
                        handle(m)
                    except Exception as e:
                        log("handle error", type(e).__name__, str(e)[:200])
        except Exception as e:
            log("poll error", type(e).__name__)
            time.sleep(5)


if __name__ == "__main__":
    main()
