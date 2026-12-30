#!/usr/bin/env bash
# يفتح «بُعد» من داخل تطبيق ريشة نفسه على المحاكي
out=bud/ci-inside; rm -rf $out; mkdir -p $out
adb install -r -g app/build/outputs/apk/release/*.apk >/dev/null
adb logcat -c
adb shell monkey -p com.risha.studio -c android.intent.category.LAUNCHER 1 >/dev/null 2>&1
sleep 20
shot() { sleep 3; adb exec-out screencap -p > $out/$1.png; }
find_xy() {
  adb shell uiautomator dump /sdcard/ui.xml >/dev/null; adb pull -q /sdcard/ui.xml $out/ui.xml
  python3 - "$1" "$out/ui.xml" <<'P'
import re,sys
for m in re.finditer(r'(?:text|content-desc)="([^"]*)"[^>]*?bounds="\[(\d+),(\d+)\]\[(\d+),(\d+)\]"',open(sys.argv[2],encoding='utf-8').read()):
    if m.group(1)==sys.argv[1]:
        a,b,c,d=map(int,m.groups()[1:]); print((a+c)//2,(b+d)//2); break
P
}
tap() {
  xy=$(find_xy "$1")
  [ -n "$xy" ] && { adb shell input tap $xy; sleep 3; return 0; }
  return 1
}
shot 1-first
tap "تخطّي"; tap "ابدأ رحلتك"; tap "ابدأ الآن"
sleep 3; shot 2-home
tap "بُعد" || echo "MISSING بُعد" >> $out/missing.txt
sleep 12; shot 3-bud
adb shell pidof com.risha.studio:bud > $out/alive.txt || echo "DEAD" > $out/alive.txt
tap "فيزياء" || echo "MISSING فيزياء" >> $out/missing.txt
shot 4-physics
adb shell input keyevent KEYCODE_BACK; sleep 5; shot 5-back
adb logcat -d | grep -E "FATAL|AndroidRuntime|UnsatisfiedLink|com.risha" | tail -80 > $out/log.txt
rm -f $out/ui.xml
