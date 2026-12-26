#!/usr/bin/env bash
# أربع حالات على نفس المحاكي، ذهاب وإياب، حتى ما يأثر اختلاف الأجهزة
mkdir -p device; adb logcat -c
one() { # الاسم، مجلد النسخة، خيار زائد
  adb install -r -g "$2/app.apk" > /dev/null && adb install -r -g "$2/test.apk" > /dev/null || { echo "ما تنصبت $1"; return 1; }
  adb shell cmd package compile -m speed-profile -f com.risha.studio > /dev/null
  adb shell am instrument -w -e tag "$1" $3 -e class com.risha.studio.DeviceTest#playbackSmoothness com.risha.studio.test/androidx.test.runner.AndroidJUnitRunner | grep -E "^OK|FAIL|Error|Exception|crash" | head -5
}
one warm v/now ""
for order in "before now noshapes r8" "r8 noshapes now before" "now before r8 noshapes"; do for k in $order; do
  case $k in noshapes) one noshapes v/now "-e shapes off";; *) one $k v/$k "";; esac
done; done
adb logcat -d | grep -h "RISHA_LAB" | sed 's/.*RISHA_LAB *: //' | tee device/smooth.txt
# وبعدها فحص كل الشاشات والفيديو على النسخة الي تنزل (المضغوطة)
adb install -r -g v/r8/app.apk && adb install -r -g v/r8/test.apk
adb logcat -c; adb shell am instrument -w com.risha.studio.test/androidx.test.runner.AndroidJUnitRunner | tee device/result.txt
adb logcat -d > device/log.txt; grep -h "RISHA_LAB" device/log.txt | sed 's/.*RISHA_LAB *: //' | tee device/lab.txt
grep -A25 "FATAL EXCEPTION" device/log.txt | head -60
adb pull /sdcard/Android/data/com.risha.studio/files device/shots || true
grep -q "^OK (" device/result.txt
