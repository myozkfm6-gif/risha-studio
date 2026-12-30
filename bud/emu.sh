#!/usr/bin/env bash
# يشغل تطبيق الفحص على المحاكي: صورة، نحت باللمس، دوران، ثم الفحص التلقائي
set -x
out=bud/ci; mkdir -p $out
P=com.risha.bud.bench
adb install -r bud/app/build/outputs/apk/release/app-release.apk
adb logcat -c
adb shell am start -n $P/com.risha.bud.MainActivity
sleep 20
adb shell input keyevent KEYCODE_ESCAPE
sleep 3
adb exec-out screencap -p > $out/1-start.png
read W H < <(python3 -c "import struct;d=open('$out/1-start.png','rb').read(24);print(*struct.unpack('>II',d[16:24]))")
# نحت: سحبتين على وسط المجسم
adb shell input swipe $((W*42/100)) $((H*40/100)) $((W*58/100)) $((H*45/100)) 1500
adb shell input swipe $((W*45/100)) $((H*60/100)) $((W*55/100)) $((H*65/100)) 1500
sleep 3
adb exec-out screencap -p > $out/2-sculpt.png
# دوران: سحبة من الفراغ
adb shell input swipe $((W*10/100)) $((H*50/100)) $((W*30/100)) $((H*50/100)) 800
sleep 3
adb exec-out screencap -p > $out/3-rotate.png
adb shell am force-stop $P
adb shell am start -n $P/com.risha.bud.MainActivity --ez auto true
for i in $(seq 1 60); do sleep 5; [ "$(adb logcat -d -s BUD:I | grep -c '300k')" -gt 0 ] && break; done
sleep 4
adb exec-out screencap -p > $out/4-bench.png
adb logcat -d -s BUD:I AndroidRuntime:E libc:F DEBUG:F > $out/log.txt
adb shell pidof $P > $out/alive.txt || echo DEAD > $out/alive.txt
