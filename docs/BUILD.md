# بناء ريشة

المتطلبات: JDK 17+، Android SDK (compileSdk 36)، NDK 29.0.14206865، Rust مع الأهداف:
`rustup target add aarch64-linux-android armv7-linux-androideabi x86_64-linux-android`

```bash
export ANDROID_HOME=/path/to/sdk ANDROID_NDK_HOME=$ANDROID_HOME/ndk/29.0.14206865
cd native && cargo test -p risha-core          # اختبارات النواة (Rust)
cd .. && ./gradlew :app:testDebugUnitTest       # اختبارات التطبيق + لقطات (SHOT_DIR=مجلد)
./gradlew :app:assembleDebug                    # APK (توقيع Debug)
```

- مهمة `rustAndroid` تبني `librisha.so` للمعماريات الثلاث تلقائياً قبل كل بناء.
- مهمة `hostLib` تبني المكتبة للحاسوب حتى تشتغل اختبارات Robolectric على نفس المحرك الحقيقي.
- بيئة بدون إنترنت: `ROBO_DIR` = مجلد فيه android-all-instrumented لـ Robolectric.

## الأمثلة
```bash
python3 tools/import_godot_cutout.py <cutout_characters/source> app/src/main/assets/examples
python3 tools/import_kenney.py "<Kenney/Platformer assets>" app/src/main/assets/examples
```
الاختبار `bundled_examples_are_valid` (Rust) و`examplesOpenRenderAndExport` (التطبيق) يتحققان من كل مثال.
