package com.risha.studio.workspace

import android.app.Activity
import android.content.ContentValues
import android.content.Context
import android.content.ContextWrapper
import android.graphics.Bitmap
import android.os.Build
import android.os.Environment
import android.os.Handler
import android.os.Looper
import android.provider.MediaStore
import android.view.PixelCopy
import androidx.compose.runtime.Composable
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalView
import com.risha.studio.ui.*

private fun Context.activity(): Activity? = when (this) { is Activity -> this; is ContextWrapper -> baseContext.activity(); else -> null }

/** يحفظ صورة بالمعرض (Pictures/Risha). */
private fun toGallery(ctx: Context, bmp: Bitmap): String? {
    val name = "Risha-" + java.text.SimpleDateFormat("yyyyMMdd-HHmmss-SSS", java.util.Locale.US).format(java.util.Date()) + ".png"
    val values = ContentValues().apply {
        put(MediaStore.MediaColumns.DISPLAY_NAME, name)
        put(MediaStore.MediaColumns.MIME_TYPE, "image/png")
        if (Build.VERSION.SDK_INT >= 29) { put(MediaStore.MediaColumns.RELATIVE_PATH, "${Environment.DIRECTORY_PICTURES}/Risha"); put(MediaStore.MediaColumns.IS_PENDING, 1) }
    }
    val cr = ctx.contentResolver
    val uri = cr.insert(MediaStore.Images.Media.EXTERNAL_CONTENT_URI, values) ?: return null
    return runCatching {
        cr.openOutputStream(uri)!!.use { check(bmp.compress(Bitmap.CompressFormat.PNG, 100, it)) }
        if (Build.VERSION.SDK_INT >= 29) cr.update(uri, ContentValues().apply { put(MediaStore.MediaColumns.IS_PENDING, 0) }, null, null)
        name
    }.getOrElse { cr.delete(uri, null, null); null }
}

/** يلتقط الشاشة مثل ما هي (بدون أشرطة النظام المخفية) ويحفظها. */
fun screenshot(ctx: Context, width: Int, height: Int, done: (String) -> Unit) {
    val window = ctx.activity()?.window
    if (window == null || width <= 0 || height <= 0) { done("ما گدرت ألتقط الشاشة"); return }
    val bmp = runCatching { Bitmap.createBitmap(width, height, Bitmap.Config.ARGB_8888) }.getOrElse { done("الذاكرة ما تكفي للقطة"); return }
    val main = Handler(Looper.getMainLooper())
    runCatching {
        PixelCopy.request(window, bmp, { r ->
            if (r != PixelCopy.SUCCESS) done("ما گدرت ألتقط الشاشة")
            else Thread {
                val name = runCatching { toGallery(ctx, bmp) }.getOrNull()
                main.post { done(if (name != null) "انحفظت اللقطة بالمعرض: Pictures/Risha/$name" else "ما انحفظت اللقطة (تأكد من صلاحية التخزين)") }
            }.start()
        }, main)
    }.onFailure { done("ما گدرت ألتقط الشاشة: ${it.message}") }
}

@Composable
fun ScreenshotButton(st: WorkState, wideBar: Boolean = false) {
    val ctx = LocalContext.current
    val view = LocalView.current
    // أندرويد 9 وأقدم يحتاج صلاحية الكتابة قبل الحفظ بالمعرض
    val ask = androidx.activity.compose.rememberLauncherForActivityResult(androidx.activity.result.contract.ActivityResultContracts.RequestPermission()) {}
    val shoot = {
        if (Build.VERSION.SDK_INT < 29 && androidx.core.content.ContextCompat.checkSelfPermission(ctx, android.Manifest.permission.WRITE_EXTERNAL_STORAGE) != android.content.pm.PackageManager.PERMISSION_GRANTED)
            ask.launch(android.Manifest.permission.WRITE_EXTERNAL_STORAGE)
        else screenshot(ctx, view.rootView.width, view.rootView.height) { st.message = it }
    }
    if (wideBar) com.risha.studio.ui.ProTool(Ic.Camera, "لقطة شاشة", onClick = shoot) else ToolButton(Ic.Camera, "لقطة شاشة", onClick = shoot)
}
