#!/usr/bin/env bash
# يفتح كرسي الخشب داخل «بُعد» ويصور الشاشة
out=bud/ci-shot; rm -rf $out; mkdir -p $out
P=com.risha.bud.bench
adb install -r bud/app/build/outputs/apk/debug/*.apk >/dev/null
adb push /tmp/chair/chair.bud /data/local/tmp/chair.bud >/dev/null
adb shell chmod 644 /data/local/tmp/chair.bud
adb shell "run-as $P mkdir -p files"
adb shell "run-as $P cp /data/local/tmp/chair.bud files/last.bud"
adb shell monkey -p $P -c android.intent.category.LAUNCHER 1 >/dev/null 2>&1
sleep 25
shot() { sleep 6; adb exec-out screencap -p > $out/$1.png; }
find_xy() {
  adb shell uiautomator dump /sdcard/ui.xml >/dev/null; adb pull -q /sdcard/ui.xml /tmp/ui.xml
  python3 - "$1" <<'P'
import re,sys
for m in re.finditer(r'text="([^"]*)"[^>]*?bounds="\[(\d+),(\d+)\]\[(\d+),(\d+)\]"',open('/tmp/ui.xml',encoding='utf-8').read()):
    if m.group(1)==sys.argv[1]:
        a,b,c,d=map(int,m.groups()[1:])
        if d-b>20: print((a+c)//2,(b+d)//2); break
P
}
tap() { xy=$(find_xy "$1"); if [ -n "$xy" ]; then adb shell input tap $xy; else echo "MISSING $1" >> $out/missing.txt; fi; sleep 3; }
shot 0-open
read W H < <(python3 -c "import struct;d=open('$out/0-open.png','rb').read(24);print(*struct.unpack('>II',d[16:24]))")
orbit() { adb shell input swipe $((W*10/100)) $((H*50/100)) $((W*$1/100)) $((H*$2/100)) 900; sleep 3; }
tap "عرض"; tap "وسّط الكل"
tap "تلوين"; shot 1-front
orbit 22 60; shot 2-three-quarter
tap "مشهد"; shot 3-parts
tap "عرض"; tap "عرض سلكي"; shot 4-wire
tap "عرض سلكي"; tap "نحت"; shot 5-clay
tap "إضاءة"; tap "وضع المصير"; shot 6-render
orbit 30 50; shot 7-side
adb shell pidof $P > $out/alive.txt || echo DEAD > $out/alive.txt
