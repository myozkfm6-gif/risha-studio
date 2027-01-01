#!/usr/bin/env bash
# يشغل «بُعد» على المحاكي: ينحت، يمر على الألسنة، ويجرب أوامر
set -x
out=bud/ci; rm -rf $out; mkdir -p $out
P=com.risha.bud.bench
adb install -r bud/app/build/outputs/apk/release/app-release.apk
adb logcat -c
adb shell am start -n $P/com.risha.bud.MainActivity
# ننتظر التطبيق يفتح بالعرض فعلاً (شاشة البداية طولية)
for i in $(seq 1 30); do
  sleep 4
  adb exec-out screencap -p > /tmp/s.png
  python3 -c "import struct,sys;d=open('/tmp/s.png','rb').read(24);w,h=struct.unpack('>II',d[16:24]);sys.exit(0 if w>h else 1)" && break
done
sleep 12
adb shell input keyevent KEYCODE_ESCAPE
sleep 3
shot() { sleep 3; adb exec-out screencap -p > $out/$1.png; }
# يضغط زر حسب نصه، وإذا ما شافه ينزل القائمة الجانبية
find_xy() {
  adb shell uiautomator dump /sdcard/ui.xml >/dev/null; adb pull -q /sdcard/ui.xml $out/ui.xml
  python3 - "$1" "$out/ui.xml" <<'P'
import re,sys
for m in re.finditer(r'text="([^"]*)"[^>]*?bounds="\[(\d+),(\d+)\]\[(\d+),(\d+)\]"',open(sys.argv[2],encoding='utf-8').read()):
    if m.group(1)==sys.argv[1]:
        a,b,c,d=map(int,m.groups()[1:])
        if d-b>20: print((a+c)//2,(b+d)//2); break
P
}
tap() {
  xy=$(find_xy "$1")
  for dir in up up up up up up up down down down down down down down down down down; do
    [ -n "$xy" ] && break
    if [ $dir = up ]; then adb shell input swipe $((W*76/100)) $((H*82/100)) $((W*76/100)) $((H*45/100)) 500
    else adb shell input swipe $((W*76/100)) $((H*45/100)) $((W*76/100)) $((H*82/100)) 500; fi
    sleep 1; xy=$(find_xy "$1")
  done
  if [ -n "$xy" ]; then adb shell input tap $xy; else echo "MISSING $1" >> $out/missing.txt; fi
  sleep 2
}
shot 01-start
read W H < <(python3 -c "import struct;d=open('$out/01-start.png','rb').read(24);print(*struct.unpack('>II',d[16:24]))")
alive() { adb shell pidof $P >/dev/null || echo "DEAD after $1" >> $out/missing.txt; }
# ───── الدفعة السادسة: التبويب الاحترافي (أول شي حتى ما يضيع إذا طال الفحص) ─────
tap "مشروع جديد"; tap "إي"; sleep 3
tap "احترافي"; alive pro-open; shot 39-pro
tap "+ عقدة…"; tap "مربعات"; tap "طبّق على المجسم"; sleep 2; alive nodes
tap "دقة النسيج: ماكو نسيج"; tap "1024"; sleep 3; alive texres
tap "خريطة من سطوع النسيج…"; tap "عمودي (Normal)"; sleep 3; alive normalmap
tap "انثر نسخ…"; tap "تمام"; sleep 3; alive instances
tap "عرض"; tap "خامات"; tap "وسّط الكل"; sleep 3; shot 40-pro-material; alive material
tap "إضاءة"; tap "وضع المصير"; sleep 4; shot 41-pro-render; alive render
tap "مشروع جديد"; tap "إي"; sleep 3
tap "عرض"; tap "صلب"; tap "نحت"
adb shell input swipe $((W*30/100)) $((H*45/100)) $((W*45/100)) $((H*50/100)) 1200
tap "مسك"; adb shell input swipe $((W*36/100)) $((H*52/100)) $((W*36/100)) $((H*25/100)) 1200
shot 02-sculpt
tap "قناع"; tap "مستطيل"; adb shell input swipe $((W*20/100)) $((H*20/100)) $((W*38/100)) $((H*75/100)) 800
shot 03-mask
tap "تحرير"; tap "تحديد بالضغط"; adb shell input tap $((W*40/100)) $((H*55/100)); tap "سحب"
shot 04-edit
tap "مجسم"; tap "إعادة بناء"
tap "عرض"; tap "عرض سلكي"
shot 05-wire
tap "عرض سلكي"; tap "مشهد"; tap "+ مكعب"
shot 06-scene
tap "تراجع"; tap "السجل"
shot 07-history
adb shell input keyevent KEYCODE_BACK
tap "مجسم"; tap "تحريك المجسم"; shot 09-handles
tap "تحريك المجسم"; tap "ارسم على المجسم"
for p in "36 40" "44 40" "44 55" "36 55"; do set -- $p; adb shell input tap $((W*$1/100)) $((H*$2/100)); sleep 1; done
shot 10-retopo
tap "تحرير"; tap "تحديد رأس"; adb shell input tap $((W*40/100)) $((H*48/100)); shot 11-vertex

tap "حفظ نسخة"
# نطلع ونرجع: لازم يرجع نفس المشهد
adb shell input keyevent KEYCODE_HOME; sleep 3; adb shell am force-stop $P
adb shell am start -n $P/com.risha.bud.MainActivity; sleep 8; tap "مشهد"
shot 08-reopen
# ───── الدفعة الثانية ─────
tap "مشروع جديد"; tap "إي"; sleep 3
stroke() { adb shell input swipe $((W*$1/100)) $((H*$2/100)) $((W*$3/100)) $((H*$4/100)) 900; sleep 1; }
tap "تلوين"; tap "على الرؤوس"; stroke 30 45 45 55; stroke 30 60 45 40; shot 12-vertex-paint
tap "صورة جديدة بهذا اللون"; sleep 3; tap "على الصورة"; stroke 33 50 40 50; shot 13-texture
tap "كاميرا"; tap "منظور الكاميرا"; tap "قاعدة الثلث"; shot 14-camera
tap "إضاءة"; tap "وضع المصير"; tap "نقطة"; tap "موجه"; sleep 3; shot 15-rendered
tap "480"
save_dialog() { sleep 6; xy=$(find_xy "SAVE"); [ -z "$xy" ] && xy=$(find_xy "Save"); if [ -n "$xy" ]; then adb shell input tap $xy; else echo "MISSING save-button" >> $out/missing.txt; adb exec-out screencap -p > $out/dialog.png; fi; }
tap "صيّر صورة PNG"; save_dialog; sleep 15
adb pull -q /sdcard/Download/bud.png $out/16-still.png || echo "MISSING png" >> $out/missing.txt
tap "صيّر فيديو MP4"; save_dialog; sleep 200
adb pull -q /sdcard/Download/bud.mp4 $out/video.mp4 || echo "MISSING mp4" >> $out/missing.txt
tap "منحني"; tap "+ بيزيه"; sleep 3; shot 17-curve
tap "عرض"; tap "صلب"; tap "عرض رباعي"; shot 18-quad
# ───── الدفعة الثالثة: العظام والتحريك ─────
tap "مشروع جديد"; tap "إي"; sleep 3
tap "عظام"; tap "هيكل بشري"; sleep 3; shot 19-rig
tap "ولّد أدوات التحكم"; tap "أوزان تلقائية لكل المجسمات"; sleep 6; shot 20-controls
tap "ارسم وزن"; stroke 35 45 40 55; sleep 2; shot 21-weights
tap "تحريك"; tap "مفتاح (الكل)"; tap "تسجيل تلقائي"; tap "دوب شيت"; sleep 3; shot 22-dopesheet
tap "تدوير"; adb shell input swipe $((W*30/100)) $((H*35/100)) $((W*42/100)) $((H*55/100)) 900; sleep 3; shot 23-pose
tap "محرر المنحنيات"; sleep 3; shot 24-graph
# ───── الدفعة الرابعة: الفيزياء ─────
tap "مشروع جديد"; tap "إي"; sleep 3
tap "فيزياء"; tap "شعر"; sleep 2; tap "احسب المحاكاة من جديد"; tap "احسب المحاكاة"; sleep 20; tap "شغّل"; sleep 4; shot 25-hair; tap "وقّف"
tap "مشروع جديد"; tap "إي"; sleep 3
tap "فيزياء"; tap "صلب فعال"; tap "احسب المحاكاة"; sleep 10; tap "شغّل"; sleep 8; shot 26-rigid
# ───── الدفعة الخامسة: الميزات الجديدة ─────
ok() { tap "طبّق"; sleep 2; alive "$1"; }
tap "مشروع جديد"; tap "إي"; sleep 3
tap "بناء"; tap "طاولة"; tap "كرسي"; tap "جدار…"; shot 27-dialog; ok wall
tap "شجرة"; ok tree; tap "درج"; ok stairs
tap "عرض"; tap "صلب"; tap "وسّط الكل"; shot 28-build
tap "تحرير"; tap "تظليل مسطح"; tap "تظليل ناعم"; tap "احسب الاتجاهات"; alive edit
tap "مجسم"; tap "+ أضف معدل…"; tap "تقسيم"; sleep 3; tap "ثبّت المعدلات"; alive nodes
tap "تلوين"; tap "ذهب"; tap "عرض"; tap "خامات"; shot 29-material
tap "تلوين"; tap "نص مجسم…"; adb shell input text "Risha"; tap "جسّم"; sleep 3; tap "عرض"; tap "وسّط الكل"; shot 30-text
tap "إضاءة"; tap "وضع المصير"; tap "تحويل الألوان: عادي"; tap "ACES"; tap "البيئة: لون العالم"; tap "غروب"; sleep 3; shot 31-grade
tap "طبقة العرض: النهائي"; tap "الاتجاهات"; sleep 3; shot 32-pass; tap "رجّع الإعدادات"
tap "صيّر بتتبع الأشعة…"; save_dialog; sleep 150
adb pull -q /sdcard/Download/bud-rt.png $out/33-traced.png || echo "MISSING traced" >> $out/missing.txt
alive trace
tap "فيزياء"; tap "تكسير"; ok fracture; tap "دخان"; ok smoke; tap "سائل من المؤشر"; ok fluid; sleep 5; tap "سطح السائل"; alive mesh; shot 34-physics
tap "مشروع جديد"; tap "إي"; sleep 3
tap "عظام"; tap "هيكل جاهز…"; tap "إنسان"; sleep 3; tap "افحص الهيكل"; sleep 2; shot 35-check; tap "تمام"; tap "تعابير الوجه"; alive bones
tap "تحريك"; tap "مشي"; ok walk; tap "+ حط حركة بالشريط…"; shot 36-motion; adb shell input keyevent KEYCODE_BACK
tap "مشهد"; tap "+ لقطة جديدة…"; ok shot
tap "اكتب سكربت…"; tap "شغّل"; sleep 3; shot 37-scene
tap "خزّن المجسم"; adb shell input text "a"; tap "خزّن"; sleep 2; tap "استدعي…"; tap "a"; tap "ضيف للمشهد"; sleep 3; alive library; shot 38-library
# ───── القوالب الجاهزة ─────
i=0
for t in "بيت" "سيارة" "طيارة" "أشجار" "حديقة" "غرفة نوم" "صالة" "ولد" "بنت" "قطة" "دب" "قارب" "صاروخ"; do
  tap "مشروع جديد"; tap "إي"; sleep 3
  tap "بناء"; tap "$t"; sleep 5; alive "template-$t"; shot 50-template-$i
  i=$((i+1))
done
tap "إضاءة"; tap "وضع المصير"; sleep 5; shot 51-template-lit
adb logcat -d -s AndroidRuntime:E libc:F DEBUG:F > $out/log.txt
adb shell pidof $P > $out/alive.txt || echo DEAD > $out/alive.txt
rm -f $out/ui.xml
