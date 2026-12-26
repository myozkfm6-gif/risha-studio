# نضغط ونسرّع مكتبة الواجهة (Compose) بس. كل شي ثاني يبقى مثل ما هو: كود ريشة، المحرك، الكاميرا وقارئ الوجه
-dontobfuscate
-keepattributes *
-keep class !androidx.compose.**,** { *; }
-dontwarn **
