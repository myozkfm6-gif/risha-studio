#!/usr/bin/env python3
"""زاحف يضغط كل زر بريشة على المحاكي (بالإنگليزي)، ويسجل الانهيارات والنصوص العربية الباقية."""
import json, os, re, subprocess, sys, time
import xml.etree.ElementTree as ET

P = "com.risha.studio"
OUT = "ci-ui"
AR = re.compile("[\u0621-\u064a]")
# أشياء تطلع برا التطبيق أو تمسح المشروع أو تغير اللغة
SKIP = re.compile(r"delete project|delete all|sign out|exit|العربية|^arabic$|share|telegram|youtube|instagram|facebook|bubble|overlay|website|rate ", re.I)
DEADLINE = time.time() + int(os.environ.get("CRAWL_SECONDS", "8400"))

res = {"tapped": [], "crashes": [], "arabic": {}, "unreached": [], "screens": 0}


def adb(*a, timeout=60):
    try:
        return subprocess.run(["adb", *a], capture_output=True, timeout=timeout).stdout
    except subprocess.TimeoutExpired:
        return b""


def sh(cmd, **k):
    return adb("shell", cmd, **k).decode("utf-8", "replace")


def nodes():
    sh("uiautomator dump /sdcard/ui.xml", timeout=40)
    x = adb("exec-out", "cat", "/sdcard/ui.xml").decode("utf-8", "replace")
    try:
        root = ET.fromstring(x)
    except ET.ParseError:
        return [], ""
    out = []
    pkg = ""

    def label(n):
        for m in n.iter("node"):
            t = m.get("text") or m.get("content-desc")
            if t:
                return t
        return ""

    for n in root.iter("node"):
        ours = n.get("package") == P
        pkg = pkg or n.get("package", "")
        b = list(map(int, re.findall(r"-?\d+", n.get("bounds", "[0,0][0,0]"))))
        t = n.get("text") or ""
        d = n.get("content-desc") or ""
        for s in (t, d):
            # أسماء المشاريع والطبقات من المستخدم مو من الواجهة
            if ours and s and AR.search(s):
                res["arabic"].setdefault(s[:160], CONTEXT[0])
        if b[2] <= b[0] or b[3] <= b[1]:
            continue
        click = n.get("clickable") == "true" or n.get("checkable") == "true" or n.get("long-clickable") == "true"
        out.append({"l": label(n)[:60], "x": (b[0] + b[2]) // 2, "y": (b[1] + b[3]) // 2, "b": b, "c": click,
                    "s": n.get("scrollable") == "true"})
    return out, pkg


CONTEXT = [""]
try:
    DONE = set(json.load(open(f"{OUT}/report.json"))["tapped"])
except (OSError, ValueError, KeyError):
    DONE = set()


def sig(ns):
    return tuple(sorted({n["l"] for n in ns if n["l"] and not re.search(r"\d", n["l"])}))


def same(a, b):
    a, b = set(a), set(b)
    return len(a & b) >= 0.8 * max(1, len(a | b))


def alive():
    return bool(sh(f"pidof {P}").strip())


def crash_text():
    log = adb("logcat", "-d", "-b", "crash").decode("utf-8", "replace")
    adb("logcat", "-c")
    return log[-2500:] if P in log else ""


def shot(name):
    png = adb("exec-out", "screencap", "-p")
    try:
        import io
        from PIL import Image
        im = Image.open(io.BytesIO(png)).convert("RGB")
        im.thumbnail((900, 900))
        im.save(f"{OUT}/{name}.jpg", quality=60)
    except Exception:
        pass


def tap(n, wait=1.6):
    sh(f"input tap {n['x']} {n['y']}")
    time.sleep(wait)


def check(what):
    c = crash_text()
    if c or not alive():
        res["crashes"].append({"after": what, "log": c or "process gone"})
        shot(f"crash{len(res['crashes'])}")
        return False
    return True


def launch():
    sh(f"am force-stop {P}")
    time.sleep(1)
    sh(f"am start -n {P}/.MainActivity")
    time.sleep(12)
    sh("am broadcast -a android.intent.action.CLOSE_SYSTEM_DIALOGS")


def find(ns, text):
    for n in ns:
        if n["l"] == text:
            return n
    for n in ns:
        if n["l"].startswith(text):
            return n


def scroll_find(text, tries=6):
    """يدور على زر، ويسحب الأشرطة والقوائم حتى يلگاه."""
    ns, _ = nodes()
    n = find(ns, text)
    i = 0
    while not n and i < tries * 2:
        back = i < tries
        for s in [m for m in ns if m["s"]]:
            b = s["b"]
            wide = b[2] - b[0] > b[3] - b[1]
            lo, hi = (15, 85) if wide else (25, 80)
            a, z = (lo, hi) if back else (hi, lo)
            if wide:
                sh(f"input swipe {b[0] + (b[2]-b[0])*a//100} {s['y']} {b[0] + (b[2]-b[0])*z//100} {s['y']} 150")
            else:
                sh(f"input swipe {s['x']} {b[1] + (b[3]-b[1])*a//100} {s['x']} {b[1] + (b[3]-b[1])*z//100} 150")
        time.sleep(0.8)
        ns, _ = nodes()
        n = find(ns, text)
        i += 1
    return n


def collect_all():
    """كل الأزرار بالشاشة ويا المخفية بالتمرير."""
    seen = {}
    stale = 0
    for _ in range(10):
        ns, _p = nodes()
        new = 0
        for n in ns:
            if n["c"] and n["l"] and n["l"] not in seen:
                seen[n["l"]] = n
                new += 1
        stale = stale + 1 if new == 0 else 0
        sc = [m for m in ns if m["s"]]
        if not sc or stale >= 2:
            break
        for s in sc:
            b = s["b"]
            if b[2] - b[0] > b[3] - b[1]:
                sh(f"input swipe {b[0] + (b[2]-b[0])*85//100} {s['y']} {b[0] + (b[2]-b[0])*20//100} {s['y']} 300")
            else:
                sh(f"input swipe {s['x']} {b[1] + (b[3]-b[1])*80//100} {s['x']} {b[1] + (b[3]-b[1])*30//100} 300")
        time.sleep(0.8)
    return list(seen)


def restore(path, base):
    """يرجع للشاشة الأساسية: رجوع، وإذا ضاع يعيد فتح التطبيق ويمشي المسار."""
    for _ in range(3):
        ns, pkg = nodes()
        if pkg == P and same(sig(ns), base):
            return True
        if not alive():
            break
        sh("input keyevent 4")
        time.sleep(1)
    launch()
    for step in path:
        n = scroll_find(step)
        if not n:
            return False
        tap(n, 4)
    return True


def crawl(name, path, depth):
    """يضغط كل زر بالشاشة الي يوصلها path، وينزل بالقوائم الي تنفتح."""
    CONTEXT[0] = name
    if not restore(path, ()):
        res["unreached"].append(name)
        return
    ns, _ = nodes()
    base = sig(ns)
    items = collect_all()
    res["screens"] += 1
    shot(f"s-{res['screens']:02d}")
    print(name, len(items), items, flush=True)
    # الي ما انضغط بالمرة الفاتت يجي أول
    items.sort(key=lambda l: f"{name} > {l}" in DONE)
    for label in items:
        if label.isdigit() and int(label) > 2:
            continue
        if time.time() > DEADLINE:
            res["unreached"].append(f"{name} > {label} (الوقت خلص)")
            continue
        if SKIP.search(label):
            continue
        CONTEXT[0] = f"{name} > {label}"
        n = scroll_find(label)
        if not n:
            if not restore(path, base) or not (n := scroll_find(label)):
                res["unreached"].append(CONTEXT[0])
                continue
        before = sig(nodes()[0])
        tap(n)
        res["tapped"].append(CONTEXT[0])
        if not check(CONTEXT[0]):
            restore(path, base)
            continue
        ns2, pkg = nodes()
        if pkg != P:
            sh("input keyevent 4")
            time.sleep(1.5)
            restore(path, base)
            continue
        after = sig(ns2)
        fresh = [m for m in ns2 if m["c"] and m["l"] and m["l"] not in before]
        if len(set(after) - set(before)) >= 2 and fresh:
            shot(re.sub(r"[^A-Za-z0-9]+", "_", CONTEXT[0])[-60:])
            if depth > 0:
                sub = [m["l"] for m in fresh]
                for s in sub[:30]:
                    if time.time() > DEADLINE or SKIP.search(s):
                        continue
                    CONTEXT[0] = f"{name} > {label} > {s}"
                    ns3, _ = nodes()
                    m = find(ns3, s)
                    if not m:
                        restore(path, base)
                        o = scroll_find(label)
                        if not o:
                            break
                        tap(o)
                        m = scroll_find(s, 3)
                        if not m:
                            res["unreached"].append(CONTEXT[0])
                            continue
                    tap(m, 1.2)
                    res["tapped"].append(CONTEXT[0])
                    if not check(CONTEXT[0]):
                        restore(path, base)
                        o = scroll_find(label)
                        if o:
                            tap(o)
        if not same(sig(nodes()[0]), base):
            restore(path, base)
        json.dump(res, open(f"{OUT}/report.json", "w"), ensure_ascii=False, indent=1)


def main():
    os.makedirs(OUT, exist_ok=True)
    adb("install", "-r", "-g", sys.argv[1], timeout=300)
    launch()
    sh(f"run-as {P} mkdir -p shared_prefs files/projects")
    open("/tmp/risha.xml", "w").write(
        "<?xml version='1.0' encoding='utf-8' standalone='yes' ?>\n<map>\n"
        '<boolean name="onboarded" value="true" />\n<string name="lang">en</string>\n</map>\n')
    adb("push", "/tmp/risha.xml", "/data/local/tmp/risha.xml")
    adb("push", "/tmp/sample/sample.risha", "/data/local/tmp/sample.risha")
    sh("chmod 644 /data/local/tmp/risha.xml /data/local/tmp/sample.risha")
    sh(f"run-as {P} cp /data/local/tmp/risha.xml shared_prefs/risha.xml")
    sh(f"run-as {P} cp /data/local/tmp/sample.risha files/projects/sample.risha")
    sh("settings put global hide_error_dialogs 1")
    # أول فتح جان بالعربي قبل ما نحط الإعداد: ما نحسبه
    launch()
    res["arabic"].clear()
    adb("logcat", "-c")
    # مساحة العمل أولاً: هي الأهم
    crawl("workspace", ["sample"], 1)
    crawl("home", [], 1)
    json.dump(res, open(f"{OUT}/report.json", "w"), ensure_ascii=False, indent=1)
    print("TAPPED", len(res["tapped"]), "CRASHES", len(res["crashes"]), "ARABIC", len(res["arabic"]), "UNREACHED", len(res["unreached"]))


main()
