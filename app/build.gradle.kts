// نسخة السوق: ./gradlew :app:bundleRelease -Prisha.store=true
// بدون الأمثلة الي ما عدنا إذن نشرها، وغير موقعة (صاحب التطبيق يوقعها بمفتاحه).
plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
    id("org.jetbrains.kotlin.plugin.compose")
}

// الإشعارات: الملف مو بالمستودع (عام). بدونه التطبيق ينبني عادي والإشعارات بس تتعطل
if (file("google-services.json").isFile) apply(plugin = "com.google.gms.google-services")

val store = providers.gradleProperty("risha.store").orNull == "true"
// فحص المحاكي (device-check.yml): معمارية x86_64 بس، والاختبار على نسخة release الحقيقية
val device = providers.gradleProperty("risha.device").orNull == "true"

// اختبارات سريعة (RISHA_HOSTLIB): بدون مكتبات الموبايل وبدون إعادة توليد الأمثلة. أي بناء تطبيق يسوي الكل دائماً
val fastTests = System.getenv("RISHA_HOSTLIB") != null && gradle.startParameter.taskNames.let { t -> t.isNotEmpty() && t.all { "UnitTest" in it || "--tests" in it || "*" in it } }

android {
    namespace = "com.risha.studio"
    compileSdk = 36
    ndkVersion = "29.0.14206865"

    defaultConfig {
        applicationId = "com.risha.studio"
        minSdk = 26
        targetSdk = 36
        versionCode = 58
        versionName = "4.7.0"
        // مفتاح الناشر العام (من تطبيق الأدمن). فارغ = المحتوى المنشور معطل
        buildConfigField("String", "PUBLISHER_KEY", "\"${file("publisher.pub").takeIf { it.isFile }?.readText()?.trim().orEmpty().replace("\r", "").replace("\n", "\\n")}\"")
        buildConfigField("String", "CONTENT_BASE", "\"https://raw.githubusercontent.com/myozkfm6-gif/risha-content/main/\"")
        ndk { abiFilters += if (device) listOf("x86_64") else listOf("arm64-v8a", "armeabi-v7a", "x86_64") }
        testInstrumentationRunner = "androidx.test.runner.AndroidJUnitRunner"
    }

    if (device) testBuildType = "release"
    buildTypes {
        release {
            isMinifyEnabled = providers.gradleProperty("risha.r8").orNull != "false"
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"), "proguard-rules.pro")
            if (device) proguardFiles("device-rules.pro")
            // نسخ الاختبار تُوقَّع بمفتاح debug فقط؛ لا يوجد مفتاح نشر هنا.
            signingConfig = if (store) null else signingConfigs.getByName("debug")
        }
    }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    buildFeatures { compose = true; buildConfig = true }
    // قارئ الوجه لأجهزة ARM بس (x86 = المحاكي)، حتى ما يكبر التطبيق
    packaging { jniLibs { useLegacyPackaging = false; excludes += (if (store || device) emptyList() else listOf("lib/x86_64/**")) + listOf("lib/x86_64/libmediapipe*", "lib/x86/**", "lib/**/libLiteRtClGl*") } }
    testOptions {
        unitTests.isIncludeAndroidResources = true
        unitTests.all { t ->
            // كل ملف اختبارات ببرنامج مستقل: Compose يخلي حالة عامة مربوطة بخيط الشاشة مال الاختبار الي قبله
            t.setForkEvery(1); t.maxParallelForks = 3
            System.getenv("ROBO_DIR")?.let { t.systemProperty("robolectric.offline", "true"); t.systemProperty("robolectric.dependency.dir", it) }
            System.getenv("SHOT_DIR")?.let { t.systemProperty("shot.dir", it) }
            // مكتبة النواة المبنية للحاسوب حتى تشتغل اختبارات الواجهة بنفس المحرك الحقيقي
            t.environment("LC_ALL", "C.UTF-8"); t.jvmArgs("-Dsun.jnu.encoding=UTF-8", "-Dfile.encoding=UTF-8")
            // RISHA_HOSTLIB: مكتبة مبنية مسبقاً للتطوير السريع؛ بدونها تنبني النسخة الكاملة
            val ready = System.getenv("RISHA_HOSTLIB")?.takeIf { fastTests && File(it).isFile }
            t.systemProperty("risha.hostlib", ready ?: rootProject.file("native/target/release/librisha.so").absolutePath)
            if (ready == null) t.dependsOn(":app:hostLib")
        }
    }
}

kotlin { compilerOptions { jvmTarget.set(org.jetbrains.kotlin.gradle.dsl.JvmTarget.JVM_17) } }
composeCompiler { includeSourceInformation.set(false) }

dependencies {
    implementation(platform("androidx.compose:compose-bom:2026.05.01"))
    implementation("androidx.compose.material3:material3")
    implementation("androidx.compose.ui:ui")
    implementation("androidx.compose.foundation:foundation")
    implementation("androidx.activity:activity-compose:1.13.0")
    implementation("androidx.core:core-ktx:1.17.0")
    implementation("androidx.lifecycle:lifecycle-runtime-compose:2.8.7")
    implementation("org.jetbrains.kotlinx:kotlinx-coroutines-android:1.11.0")
    // الأداء بالكاميرا: قراءة الوجه والجسم داخل الجهاز (Apache-2)
    implementation("com.google.mediapipe:tasks-vision:1.5.0") {
        // إحصائيات استعمال گوگل: ما نرسل شي
        exclude(group = "com.google.android.datatransport")
    }
    implementation("androidx.camera:camera-camera2:1.5.1")
    implementation("androidx.camera:camera-lifecycle:1.5.1")
    // إشعارات ريشة (بدون تحليلات)
    implementation("com.google.firebase:firebase-messaging:25.0.0") {
        // نفس قاعدة قارئ الوجه: البديل الفاضي بمكانها، فما تنرسل إحصائيات
        exclude(group = "com.google.android.datatransport")
    }
    // إحصائيات البانر والإشعارات (بدون معرّف الإعلانات)
    implementation("com.google.firebase:firebase-analytics:23.0.0")
    testImplementation("junit:junit:4.13.2")
    testImplementation("org.robolectric:robolectric:4.14.1")
    if (device) { androidTestImplementation("androidx.test:runner:1.6.2"); androidTestImplementation("androidx.test:core:1.6.1"); androidTestImplementation("androidx.test.ext:junit:1.2.1") }
}

// ───── نواة ريشة (Rust) لكل معمارية، تُبنى بـ cargo وتُضاف كمكتبات أصلية ─────
val abis = if (device) mapOf("x86_64" to "x86_64-linux-android") else mapOf("arm64-v8a" to "aarch64-linux-android", "armeabi-v7a" to "armv7-linux-androideabi", "x86_64" to "x86_64-linux-android")
val nativeDir = rootProject.file("native")
val jniOut = layout.buildDirectory.dir("generated/risha-jni")
val rustAndroid by tasks.registering(Exec::class) {
    inputs.dir(nativeDir.resolve("core/src")); inputs.dir(nativeDir.resolve("ffi/src"))
    inputs.files(nativeDir.resolve("Cargo.toml"), nativeDir.resolve("core/Cargo.toml"), nativeDir.resolve("ffi/Cargo.toml"))
    outputs.dir(jniOut)
    workingDir(nativeDir)
    val stubs = layout.buildDirectory.dir("generated/ndk-stubs").get().asFile
    val bin = File(android.ndkDirectory, "toolchains/llvm/prebuilt/linux-x86_64/bin")
    for ((_, triple) in abis) {
        val clang = if (triple.startsWith("armv7")) "armv7a-linux-androideabi26-clang" else "${triple}26-clang"
        environment("CARGO_TARGET_${triple.uppercase().replace('-', '_')}_LINKER", File(bin, clang).path)
        environment("CC_${triple.replace('-', '_')}", File(bin, clang).path)
        // فاتح RAR مكتوب بـC++: نربط مكتبتها داخل librisha.so حتى ما نحتاج ملف ثاني بالتطبيق
        environment("CXX_${triple.replace('-', '_')}", File(bin, clang + "++").path)
        environment("AR_${triple.replace('-', '_')}", File(bin, "llvm-ar").path)
        // صفحات 16KB (أندرويد 15+)
        environment("CARGO_TARGET_${triple.uppercase().replace('-', '_')}_RUSTFLAGS", "-C link-arg=-Wl,-z,max-page-size=16384 -L native=${stubs.path} -C link-arg=-lc++_static -C link-arg=-lc++abi -C link-arg=-Wl,-z,defs")
    }
    environment("CXXSTDLIB", "c++_static")
    // أندرويد عنده pthread داخل libc، فننطي الرابط مكتبة فارغة بهالاسم
    doFirst { stubs.mkdirs(); File(stubs, "libpthread.a").writeText("!<arch>\n") }
    commandLine(listOf("cargo", "build", "--release", "-p", "risha-ffi") + abis.values.flatMap { listOf("--target", it) })
    doLast {
        for ((abi, triple) in abis) {
            val so = nativeDir.resolve("target/$triple/release/librisha.so")
            check(so.isFile) { "missing $so" }
            so.copyTo(jniOut.get().file("$abi/librisha.so").asFile, overwrite = true)
        }
    }
}
android.sourceSets["main"].jniLibs.srcDir(jniOut)
if (!fastTests) tasks.named("preBuild") { dependsOn(rustAndroid) }

// ───── «بُعد»: المحرك الثاني (ثلاثي الأبعاد). كوده بمجلد bud/ ويدخل التطبيق بشاشته وبعملية مستقلة ─────
val budDir = rootProject.file("bud")
val budOut = layout.buildDirectory.dir("generated/bud-jni")
val budAndroid by tasks.registering(Exec::class) {
    inputs.dir(budDir.resolve("core/src")); inputs.files(budDir.resolve("core/Cargo.toml"), budDir.resolve("build-native.sh"))
    outputs.dir(budOut)
    environment("NDK", android.ndkDirectory.path)
    environment("BUD_OUT", budOut.get().asFile.path)
    commandLine(listOf("bash", budDir.resolve("build-native.sh").path) + abis.keys)
}
android.sourceSets["main"].java.srcDir(budDir.resolve("app/src/main/java"))
android.sourceSets["main"].jniLibs.srcDir(budOut)
if (!fastTests) tasks.named("preBuild") { dependsOn(budAndroid) }

// ───── أمثلة موهو: تنبني من ملفاتها الأصلية بمستورد ريشة الحالي ويا كل بناء ─────
// أي إصلاح بالمستورد يوصل للأمثلة المرفقة بنفس النسخة (examples-src/moho → assets/examples)
val mohoSrc = rootProject.file("examples-src/moho")
val mohoExamples by tasks.registering(Exec::class) {
    inputs.dir(mohoSrc); inputs.dir(nativeDir.resolve("core/src")); inputs.file(rootProject.file("tools/build_moho_examples.py"))
    outputs.file(file("src/main/assets/examples/index.json"))
    workingDir(rootProject.projectDir)
    commandLine("sh", "-c", "cd native && cargo build --release -p risha-cli -q && cd .. && python3 tools/build_moho_examples.py native/target/release/risha")
}
if (!fastTests) tasks.named("preBuild") { dependsOn(mohoExamples) }
// أمثلة خاصة (examples-src/private، مو بالمستودع): تدخل نسخة صاحب ريشة بس، ونسخة السوق ما بيها
if (!store && rootProject.file("examples-src/private/list.json").isFile) {
    val privateExamples by tasks.registering(Exec::class) {
        dependsOn(mohoExamples)
        inputs.dir(rootProject.file("examples-src/private")); inputs.dir(nativeDir.resolve("core/src")); inputs.file(rootProject.file("tools/build_moho_examples.py"))
        outputs.file(file("private-assets/examples_private/index.json"))
        workingDir(rootProject.projectDir)
        commandLine("python3", "tools/build_moho_examples.py", "native/target/release/risha", "examples-src/private", "app/private-assets/examples_private")
    }
    android.sourceSets["main"].assets.srcDir("private-assets")
    if (!fastTests) tasks.named("preBuild") { dependsOn(privateExamples) }
}

// صور شخصيات قسم الفنانين (صور عرض بس، ملفات الشخصيات نفسها مو بالتطبيق ولا بالمستودع).
val marketAssets = file("market-assets")
if (!store && marketAssets.isDirectory) android.sourceSets["main"].assets.srcDir(marketAssets)

if (store) {
    val storeAssets by tasks.registering(Exec::class) {
        dependsOn(mohoExamples)
        val out = layout.buildDirectory.dir("generated/store-assets").get().asFile
        inputs.dir("src/main/assets"); inputs.file(rootProject.file("tools/store_assets.py")); outputs.dir(out)
        commandLine("python3", rootProject.file("tools/store_assets.py").path, file("src/main/assets").path, out.path)
    }
    android.sourceSets["main"].assets.setSrcDirs(listOfNotNull(layout.buildDirectory.dir("generated/store-assets"), marketAssets.takeIf { it.isDirectory }))
    tasks.named("preBuild") { dependsOn(storeAssets) }
}

val hostLib by tasks.registering(Exec::class) {
    inputs.dir(nativeDir.resolve("core/src")); inputs.dir(nativeDir.resolve("ffi/src"))
    outputs.file(nativeDir.resolve("target/release/librisha.so"))
    workingDir(nativeDir)
    commandLine("cargo", "build", "--release", "-p", "risha-ffi")
}
