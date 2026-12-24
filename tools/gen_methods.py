#!/usr/bin/env python3
"""يولّد bot/engine_methods.json: كل أوامر محرك ريشة (Engine::call) وأسماء معاملاتها، مقروءة من الكود نفسه."""
import re, json, os, sys
root = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
src = os.path.join(root, "native/core/src")
out = {}
for fn in sorted(os.listdir(src)):
    if not fn.endswith(".rs"): continue
    s = open(os.path.join(src, fn), encoding="utf-8").read()
    arms = list(re.finditer(r'^\s{8,16}"([a-z_]+)"(?:\s*\|\s*"[a-z_]+")*\s*=>', s, re.M))
    for i, m in enumerate(arms):
        body = s[m.end(): arms[i + 1].start() if i + 1 < len(arms) else min(len(s), m.end() + 4000)]
        # تعليق قبل السطر (إن وجد)
        pre = s[:m.start()].rstrip().splitlines()[-1].strip() if m.start() else ""
        doc = pre[2:].strip(" /") if pre.startswith("//") else ""
        args = []
        for a in re.findall(r'(?:a|args|v|p)\s*(?:\.get\(\s*|\[\s*)"([a-zA-Z_0-9]+)"', body[:3000]):
            if a not in args: args.append(a)
        # القراءة بالدوال المساعدة: f(a, "from")، s(a, "name")، u(a, "layer") ... واختيار الشخصية who(a)
        for a in re.findall(r'\b[a-z_]+\(\s*a,\s*"([a-zA-Z_0-9]+)"', body[:3000]):
            if a not in args: args.append(a)
        if re.search(r'\bwho\(a\)', body[:3000]): args.append("who")
        names = re.findall(r'"([a-z_]+)"', s[m.start():m.end()])
        for n in names:
            if n not in out: out[n] = {"args": args, "doc": doc, "file": fn}
json.dump(out, open(os.path.join(root, "bot/engine_methods.json"), "w"), ensure_ascii=False, indent=0, sort_keys=True)
print(len(out), "methods")
