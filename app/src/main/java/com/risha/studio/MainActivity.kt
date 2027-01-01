package com.risha.studio

import android.content.Context
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.BackHandler
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.togetherWith
import androidx.compose.runtime.*
import androidx.compose.ui.platform.LocalContext
import com.risha.studio.engine.Native
import com.risha.studio.engine.Project
import com.risha.studio.home.HomeScreen
import com.risha.studio.home.ProjectStore
import com.risha.studio.onboarding.OnboardingScreen
import com.risha.studio.splash.SplashScreen
import com.risha.studio.ui.RishaTheme
import com.risha.studio.workspace.WorkspaceScreen
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

sealed interface Screen {
    data object Splash : Screen
    data object Onboarding : Screen
    data object Home : Screen
    data class Work(val project: Project) : Screen
}

/** ملفات وصلت لريشة من «مشاركة» أو «فتح بواسطة» (تلجرام، الملفات...): الشاشة الرئيسية تستوردها. */
object Incoming {
    var uris by mutableStateOf<List<android.net.Uri>>(emptyList())
    fun take(intent: android.content.Intent?) {
        intent ?: return
        val list = when (intent.action) {
            android.content.Intent.ACTION_VIEW -> listOfNotNull(intent.data)
            android.content.Intent.ACTION_SEND -> listOfNotNull(
                if (android.os.Build.VERSION.SDK_INT >= 33) intent.getParcelableExtra(android.content.Intent.EXTRA_STREAM, android.net.Uri::class.java)
                else @Suppress("DEPRECATION") intent.getParcelableExtra(android.content.Intent.EXTRA_STREAM))
            android.content.Intent.ACTION_SEND_MULTIPLE ->
                (if (android.os.Build.VERSION.SDK_INT >= 33) intent.getParcelableArrayListExtra(android.content.Intent.EXTRA_STREAM, android.net.Uri::class.java)
                else @Suppress("DEPRECATION") intent.getParcelableArrayListExtra(android.content.Intent.EXTRA_STREAM)) ?: emptyList()
            else -> emptyList()
        }
        if (list.isNotEmpty()) uris = uris + list
    }
}

class MainActivity : ComponentActivity() {
    override fun onNewIntent(intent: android.content.Intent) {
        super.onNewIntent(intent)
        com.risha.studio.remote.Remote.fromNotification(this, intent)
        Incoming.take(intent)
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        if (savedInstanceState == null) Incoming.take(intent)
        com.risha.studio.engine.CrashLog.install(this)
        enableEdgeToEdge()
        highestRefreshRate()
        com.risha.studio.bubble.Bubble.restore(this)
        com.risha.studio.engine.Mem.init(this)
        // غرفة الوكلاء انحذفت: نمسح رمز الربط القديم من الجهاز
        deleteSharedPreferences("risha_agents")
        com.risha.studio.ui.ThemePrefs.load(this)
        com.risha.studio.ui.Lang.load(this)
        com.risha.studio.push.Push.start(this)
        com.risha.studio.remote.Remote.loadCached(this)
        if (savedInstanceState == null) com.risha.studio.remote.Remote.fromNotification(this, intent)
        com.risha.studio.ui.Pro.light = getSharedPreferences("risha", 0).getBoolean("ws_light", false)
        setContent { RishaTheme { RishaApp() } }
        com.risha.studio.ui.VirtualMouse.attach(this) { super.dispatchTouchEvent(it) }
    }

    override fun dispatchTouchEvent(e: android.view.MotionEvent) = com.risha.studio.ui.VirtualMouse.dispatch(e) || super.dispatchTouchEvent(e)

    override fun onDestroy() {
        com.risha.studio.ui.VirtualMouse.detach(this)
        super.onDestroy()
    }

    override fun dispatchGenericMotionEvent(e: android.view.MotionEvent) = com.risha.studio.engine.Pad.motion(e) || super.dispatchGenericMotionEvent(e)
    override fun dispatchKeyEvent(e: android.view.KeyEvent) = com.risha.studio.engine.Pad.key(e) || super.dispatchKeyEvent(e)
    // الاختصارات بس إذا محد أخذ الزر (حقل الكتابة ياخذه أول)
    override fun onKeyDown(code: Int, e: android.view.KeyEvent) = com.risha.studio.workspace.Shortcuts.key(e) || super.onKeyDown(code, e)

    override fun onTrimMemory(level: Int) {
        super.onTrimMemory(level)
        // الجهاز ضايق بالذاكرة (أو التطبيق راح للخلفية): نفضي المخازن المؤقتة قبل ما أندرويد يسد التطبيق
        @Suppress("DEPRECATION")
        if (level == android.content.ComponentCallbacks2.TRIM_MEMORY_RUNNING_CRITICAL || level == android.content.ComponentCallbacks2.TRIM_MEMORY_RUNNING_LOW || level >= android.content.ComponentCallbacks2.TRIM_MEMORY_BACKGROUND) com.risha.studio.engine.Mem.trim()
    }

    /** نطلب أعلى معدل تحديث تدعمه الشاشة (90 أو 120 هرتز) بنفس الدقة؛ بدونها أندرويد يخلي التطبيق على 60 غالباً. */
    private fun highestRefreshRate() = runCatching {
        @Suppress("DEPRECATION") val d = if (android.os.Build.VERSION.SDK_INT >= 30) display else windowManager.defaultDisplay
        d ?: return@runCatching
        val cur = d.mode
        val best = d.supportedModes.filter { it.physicalWidth == cur.physicalWidth && it.physicalHeight == cur.physicalHeight }.maxByOrNull { it.refreshRate } ?: return@runCatching
        window.attributes = window.attributes.also { it.preferredDisplayModeId = best.modeId; it.preferredRefreshRate = best.refreshRate }
    }
}

@Composable
fun RishaApp() {
    val ctx = LocalContext.current
    val prefs = remember { ctx.getSharedPreferences("risha", Context.MODE_PRIVATE) }
    val store = remember { ProjectStore(ctx) }
    var screen by remember { mutableStateOf<Screen>(Screen.Splash) }
    var progress by remember { mutableFloatStateOf(0f) }
    var loadError by remember { mutableStateOf<String?>(null) }

    LaunchedEffect(Unit) {
        // تحميل حقيقي: المكتبة الأصلية، ثم الأمثلة المرفقة، ثم قائمة المشاريع
        try {
            withContext(Dispatchers.IO) { Native.load() }
            progress = 0.4f
            withContext(Dispatchers.IO) { com.risha.studio.home.Examples.ensureIndex(ctx) }
            progress = 0.8f
            withContext(Dispatchers.IO) { store.list() }
            progress = 1f
            kotlinx.coroutines.delay(250)
            screen = if (prefs.getBoolean("onboarded", false)) Screen.Home else Screen.Onboarding
        } catch (t: Throwable) {
            loadError = "تعذّر تشغيل محرك ريشة: ${t.message}"
        }
    }

    // إذن الإشعارات (أندرويد ١٣ وفوق): نسأل مرة وحدة من يوصل المستخدم للرئيسية
    val askPush = androidx.activity.compose.rememberLauncherForActivityResult(androidx.activity.result.contract.ActivityResultContracts.RequestPermission()) { }
    LaunchedEffect(screen is Screen.Home) {
        if (screen is Screen.Home && com.risha.studio.push.Push.shouldAsk(ctx)) {
            prefs.edit().putBoolean("push_asked", true).apply()
            runCatching { askPush.launch(android.Manifest.permission.POST_NOTIFICATIONS) }
        }
    }

    LaunchedEffect(Unit) { com.risha.studio.remote.Remote.refresh(ctx) }

    // مساحة العمل تفتح بالعرضي تلقائياً (حسب الإعدادات)، وباقي الشاشات حسب وضع الجهاز
    val act = ctx as? android.app.Activity
    LaunchedEffect(screen) {
        act?.requestedOrientation = if (screen is Screen.Work) com.risha.studio.ui.Orient.workspace(ctx, com.risha.studio.info.Prefs.landscape(ctx))
            else android.content.pm.ActivityInfo.SCREEN_ORIENTATION_UNSPECIFIED
    }
    LaunchedEffect(Incoming.uris, screen) {
        val s = screen
        if (Incoming.uris.isNotEmpty() && s is Screen.Work) { withContext(Dispatchers.IO) { runCatching { s.project.save() } }; s.project.close(); screen = Screen.Home }
        if (Incoming.uris.isNotEmpty() && screen is Screen.Onboarding) { prefs.edit().putBoolean("onboarded", true).apply(); screen = Screen.Home }
    }
    AnimatedContent(screen, transitionSpec = { fadeIn() togetherWith fadeOut() }, label = "screen",
        contentKey = { it::class }) { s ->
        when (s) {
            Screen.Splash -> SplashScreen(progress, loadError)
            Screen.Onboarding -> OnboardingScreen { prefs.edit().putBoolean("onboarded", true).apply(); screen = Screen.Home }
            Screen.Home -> HomeScreen(store, onOpen = { screen = Screen.Work(it) }, onShowIntro = { screen = Screen.Onboarding })
            is Screen.Work -> {
                BackHandler { }
                WorkspaceScreen(s.project, store, onClose = { s.project.close(); screen = Screen.Home })
            }
        }
    }
}
