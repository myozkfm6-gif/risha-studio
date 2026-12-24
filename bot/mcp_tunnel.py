#!/usr/bin/env python3
"""نفق صادر لخادم MCP عبر localtunnel (بروتوكوله بسيط: اتصالات TCP صادرة لمنفذ يعطيه الخادم).

ليش مو Cloudflare المجاني: يصد اسم المتصل Claude-User بـ403 (شوف tunnel-test.yml).
الاسم الفرعي ثابت ومشتق من الرمز السري (HMAC)، فالرابط ما يتغير ويا إعادة التشغيل.
ما نكتب الرابط ولا الرمز بالسجل أبداً.
"""
import asyncio, hashlib, hmac, json, os, sys, time, urllib.request

ROOT = os.path.dirname(os.path.abspath(__file__))
HOST = "localtunnel.me"
LOCAL = ("127.0.0.1", int(os.environ.get("RISHA_MCP_PORT", "8099")))


def read(name):
    try:
        return open(os.path.join(ROOT, name)).read().strip()
    except OSError:
        return ""


def write(name, text):
    p = os.path.join(ROOT, name)
    with open(p + ".tmp", "w") as f:
        f.write(text)
    os.replace(p + ".tmp", p)


def subdomain(tk):
    return "risha-" + hmac.new(tk.encode(), b"risha-tunnel-name", hashlib.sha256).hexdigest()[:20]


def http(url, data=None, timeout=20):
    r = urllib.request.Request(url, data=data, headers={"User-Agent": "Claude-User", "Content-Type": "application/json",
                                                        "Accept": "application/json, text/event-stream"})
    with urllib.request.urlopen(r, timeout=timeout) as f:
        return f.status, f.read()


def claude_ok(url, tk):
    """نفس طلب Claude (بنفس اسم المتصل) من الرابط العام."""
    try:
        st, b = http(f"{url}/{tk}/mcp", b'{"jsonrpc":"2.0","id":1,"method":"ping"}')
        return st == 200 and json.loads(b).get("id") == 1
    except Exception as e:
        print("tunnel check:", type(e).__name__, getattr(e, "code", ""), flush=True)
        return False


async def pump(r, w):
    try:
        while True:
            b = await r.read(65536)
            if not b:
                break
            w.write(b)
            await w.drain()
    except (OSError, asyncio.IncompleteReadError):
        pass
    finally:
        try:
            w.close()
        except OSError:
            pass


async def worker(host, port):
    """اتصال صادر واحد: ينتظر طلب، يوصله للخادم المحلي، وبعد ما يخلص يفتح غيره."""
    fails = 0
    while True:
        try:
            rr, rw = await asyncio.wait_for(asyncio.open_connection(host, port), 15)
            fails = 0
        except (OSError, asyncio.TimeoutError):
            fails += 1
            if fails > 5:
                raise ConnectionError("remote port closed")
            await asyncio.sleep(2 * fails)
            continue
        first = b""
        try:
            first = await rr.read(65536)
            if first:
                lr, lw = await asyncio.open_connection(*LOCAL)
                lw.write(first)
                await lw.drain()
                await asyncio.gather(pump(rr, lw), pump(lr, rw))
        except OSError:
            pass
        finally:
            rw.close()
        if not first:
            await asyncio.sleep(0.5)


async def monitor(url, tk):
    loop = asyncio.get_running_loop()
    bad, announced = 0, False
    await asyncio.sleep(2)
    while True:
        if await loop.run_in_executor(None, claude_ok, url, tk):
            bad = 0
            if not announced:
                announced = True
                if read("mcp_public") != url or read("mcp_announced") != url:
                    write("mcp_public", url)
                    write("outbox/risha-mcp-link.txt",
                          f"رابط موصل ريشة لـClaude (سري، لا تنشره):\n\n{url}/{tk}/mcp\n\n"
                          "بتطبيق Claude: الموصلات ← احذف موصل ريشة القديم ← زر + ← موصل مخصص ← الصق الرابط ← إضافة.\n"
                          "ما يحتاج تسجيل دخول ولا متصفح. وهذا الرابط ثابت، ما يتغير إذا انعاد تشغيل السيرفر.")
                    write("mcp_announced", url)
                print("tunnel ready", flush=True)
        else:
            bad += 1
            if bad >= 4:
                raise ConnectionError("public check failed")
        await asyncio.sleep(120 if announced and not bad else 5)


async def once():
    tk = read("mcp_token")
    if len(tk) < 20:
        sys.exit("mcp_token missing")
    want = subdomain(tk)
    loop = asyncio.get_running_loop()
    for i in range(6):  # بعد إعادة التشغيل يبقى الاسم محجوز شوية
        _, b = await loop.run_in_executor(None, http, f"https://{HOST}/{want}")
        info = json.loads(b)
        if info.get("id") == want:
            break
        print("tunnel name busy, retry", flush=True)
        await asyncio.sleep(10)
    url = info["url"].replace("http://", "https://").rstrip("/")
    n = max(2, min(int(info.get("max_conn_count") or 4), 10))
    tasks = [asyncio.create_task(worker(HOST, int(info["port"]))) for _ in range(n)] + [asyncio.create_task(monitor(url, tk))]
    try:
        done, _ = await asyncio.wait(tasks, return_when=asyncio.FIRST_EXCEPTION)
        for d in done:
            d.result()
    finally:
        for t in tasks:
            t.cancel()


def main():
    while True:
        t0 = time.time()
        try:
            asyncio.run(once())
        except Exception as e:
            print("tunnel lost:", type(e).__name__, flush=True)
        time.sleep(3 if time.time() - t0 > 60 else 15)


if __name__ == "__main__":
    main()
