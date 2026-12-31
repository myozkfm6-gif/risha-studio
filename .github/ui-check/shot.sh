#!/usr/bin/env bash
# يفتح مشروع الفحص بريشة على المحاكي ويجرب «حالة العظام» و«أدوات الاستوديو» والماوس ويصور
out=ci-ui; rm -rf $out; mkdir -p $out
P=com.risha.studio
adb install -r app/build/outputs/apk/debug/*.apk >/dev/null || { echo INSTALL-FAILED > $out/missing.txt; exit 0; }
adb shell am start -n $P/.MainActivity >/dev/null; sleep 20
adb shell "run-as $P mkdir -p shared_prefs files/projects"
printf "<?xml version='1.0' encoding='utf-8' standalone='yes' ?>\n<map>\n<boolean name=\"onboarded\" value=\"true\" />\n<string name=\"lang\">ar</string>\n</map>\n" > /tmp/risha.xml
adb push /tmp/risha.xml /data/local/tmp/risha.xml >/dev/null
adb push /tmp/sample/sample.risha /data/local/tmp/sample.risha >/dev/null
adb shell chmod 644 /data/local/tmp/risha.xml /data/local/tmp/sample.risha
adb shell "run-as $P cp /data/local/tmp/risha.xml shared_prefs/risha.xml"
adb shell "run-as $P cp /data/local/tmp/sample.risha files/projects/sample.risha"
# مشغّل المحاكي البطيء يطلع «isn't responding» ويغطي التطبيق
adb shell settings put global hide_error_dialogs 1
restart() { adb shell am force-stop $P; sleep 2; adb shell am start -n $P/.MainActivity >/dev/null; sleep 18; adb shell am broadcast -a android.intent.action.CLOSE_SYSTEM_DIALOGS >/dev/null 2>&1; }
shot() { sleep 4; adb exec-out screencap -p > $out/$1.png; }
dump() { adb shell uiautomator dump /sdcard/ui.xml >/dev/null; adb pull -q /sdcard/ui.xml /tmp/ui.xml; cp /tmp/ui.xml $out/$1.xml 2>/dev/null; }
# يدور على النص أو وصف الأيقونة
find_xy() {
  adb shell uiautomator dump /sdcard/ui.xml >/dev/null; adb pull -q /sdcard/ui.xml /tmp/ui.xml
  python3 - "$1" <<'P'
import re,sys
import xml.etree.ElementTree as ET
want=sys.argv[1]; hits=[]
for n in ET.parse('/tmp/ui.xml').iter('node'):
    t=n.get('text') or ''; d=n.get('content-desc') or ''
    if want in (t,d) or (t and t.startswith(want)):
        a,b,c,e=map(int,re.findall(r'\d+',n.get('bounds')))
        if e>b and c>a: hits.append(((a+c)//2,(b+e)//2, 0 if want in (t,d) else 1))
if hits:
    h=sorted(hits,key=lambda x:x[2])[0]; print(h[0],h[1])
P
}
tap() { xy=$(find_xy "$1"); if [ -n "$xy" ]; then adb shell input tap $xy; else echo "MISSING $1" >> $out/missing.txt; fi; sleep 3; }
openp() { adb shell input swipe 540 1900 540 500 400; sleep 3; tap "sample"; sleep 9; }
restart
shot 01-home; dump home
# أسحب شريط الأزرار إذا الزر خارج الشاشة
size() { python3 -c "import struct;d=open('$out/$1.png','rb').read(24);print(*struct.unpack('>II',d[16:24]))"; }
tapbar() {
  for i in 1 2 3 4 5 6; do
    xy=$(find_xy "$1"); if [ -n "$xy" ]; then adb shell input tap $xy; sleep 3; return; fi
    for y in 12 24 36; do adb shell input swipe $((W*80/100)) $((H*y/100)) $((W*20/100)) $((H*y/100)) 300; sleep 1; done
  done
  echo "MISSING $1" >> $out/missing.txt
}
openp; shot 02-workspace; dump workspace
read W H < <(size 02-workspace)
tapbar "أدوات الاستوديو"; shot 03-tools-weights
i=4; for t in "شبكة الصورة" "المشوهات" "IK و FK" "القيود والحركة" "العصي والتبديل" "طبقات الحركة" "المنحنيات" "الحلقات والمزيد"; do
  tapbar "$t"; shot $(printf "%02d" $i)-tab; i=$((i+1)); done
dump tools
tap "إغلاق أدوات الاستوديو"
tapbar "تحريك وإنتاج"; sleep 4; shot 12-production; dump production
tapbar "حالة العظام"; shot 13-bones
tap "إخفاء الكل"; shot 14-hidden
adb shell input keyevent 4; sleep 2
tapbar "حالة العظام"
tap "إظهار الكل"; shot 15-shown
tap "إخفاء الكل"
# إغلاق وفتح: الإخفاء لازم يبقى محفوظ
adb shell input keyevent 3; sleep 5; restart; openp
tapbar "تحريك وإنتاج"; sleep 4; tapbar "حالة العظام"; shot 16-reopen
tap "إغلاق"
tapbar "ماوس متحرك"; shot 17-mouse
adb shell input swipe $((W*50/100)) $((H*70/100)) $((W*65/100)) $((H*60/100)) 600; shot 18-mouse-moved
adb shell input tap $((W*40/100)) $((H*60/100)); adb shell input tap $((W*40/100)) $((H*60/100)); shot 19-mouse-center
adb shell dumpsys meminfo $P | sed -n 1,25p > $out/mem.txt
adb shell pidof $P > $out/alive.txt || echo DEAD > $out/alive.txt
adb logcat -d | grep -A30 "FATAL EXCEPTION" | head -80 > $out/crash.txt
