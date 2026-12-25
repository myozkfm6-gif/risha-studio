#!/usr/bin/env python3
"""يتأكد أن كل مكتبة أصلية داخل الـAPK تلگه الي تحتاجه (مكتبات ورموز) بأندرويد 9: python3 tools/check_libs.py app.apk
مكتبة ناقصة = ميزة تطيح على الموبايل وما تبيّن بأي اختبار على الحاسبة."""
import glob, os, re, subprocess, sys, tempfile, zipfile
API = 28
OPT = {'libGLES', 'libvndksupport'}
def run(*a): return subprocess.run(a, capture_output=True, text=True).stdout
ndk = sorted(glob.glob(os.environ.get('ANDROID_HOME', '/opt/android-sdk') + '/ndk/*'))[-1]
libs = glob.glob(ndk + '/toolchains/llvm/prebuilt/*/sysroot/usr/lib')[0]
tri = {'arm64-v8a': 'aarch64-linux-android', 'armeabi-v7a': 'arm-linux-androideabi', 'x86_64': 'x86_64-linux-android'}
bad = 0; seen = 0
with zipfile.ZipFile(sys.argv[1]) as z, tempfile.TemporaryDirectory() as t:
    names = [n for n in z.namelist() if re.fullmatch(r'(base/)?lib/[^/]+/[^/]+\.so', n)]
    for n in names: z.extract(n, t)
    for n in names:
        d = os.path.dirname(os.path.join(t, n)); abi = os.path.basename(d); f = os.path.join(t, n); seen += 1
        need = re.findall(r'NEEDED.*\[(.+?)\]', run('readelf', '-dW', f)); have = set()
        for l in need:
            p = next((p for p in (os.path.join(d, l), f'{libs}/{tri[abi]}/{API}/{l}') if os.path.exists(p)), None)
            if not p: print(f'✗ {n}: ناقصة {l}'); bad += 1; continue
            have |= {x.split()[-1].split('@')[0] for x in run('nm', '-D', '--defined-only', p).splitlines()}
        miss = [x.split()[-1].split('@')[0] for x in run('nm', '-D', '--undefined-only', f).splitlines() if ' U ' in x]
        miss = [m for m in miss if m not in have]
        if miss: print(f'✗ {n}: رموز ما موجودة {miss[:6]} ({len(miss)})'); bad += 1
print(f'{seen} مكتبة، {bad} مشكلة')
sys.exit(bad > 0 or seen == 0)
