#!/usr/bin/env bash
mkdir -p device
adb install -r -g "$(ls app/build/outputs/apk/release/*.apk | head -1)" && adb install -r -g "$(ls app/build/outputs/apk/androidTest/release/*.apk | head -1)" || exit 1
adb shell cmd package compile -m speed-profile -f com.risha.studio
adb logcat -c
adb shell am instrument -w com.risha.studio.test/androidx.test.runner.AndroidJUnitRunner | tee device/result.txt
adb logcat -d > device/log.txt
grep -h "RISHA_LAB" device/log.txt | sed 's/.*RISHA_LAB *: //' | tee device/lab.txt
adb pull /sdcard/Android/data/com.risha.studio/files device/shots || true
grep -q "^OK (" device/result.txt
