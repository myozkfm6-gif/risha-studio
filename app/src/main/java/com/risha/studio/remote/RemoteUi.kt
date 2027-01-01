package com.risha.studio.remote

import android.content.Context
import android.graphics.BitmapFactory
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.pager.HorizontalPager
import androidx.compose.foundation.pager.rememberPagerState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.TextButton
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.window.Dialog
import com.risha.studio.BuildConfig
import com.risha.studio.ui.*
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

private fun pick(ar: String, en: String) = if (Lang.english && en.isNotBlank()) en else ar
private fun now() = System.currentTimeMillis() / 1000

@Composable
private fun picture(ref: FileRef?): ImageBitmap? {
    val ctx = LocalContext.current
    val bmp by produceState<ImageBitmap?>(null, ref) {
        value = if (ref == null) null else withContext(Dispatchers.IO) { Remote.file(ctx, ref)?.let { BitmapFactory.decodeFile(it.path)?.asImageBitmap() } }
    }
    return bmp
}

fun visibleBanners(c: Content, place: String, at: Long) = c.banners.filter { it.on && it.place == place && live(it.start, it.end, at) && (it.ar != null || it.en != null) }

private fun Banner.image() = if (Lang.english) en ?: ar else ar ?: en

/** مرة وحدة، أو كل يوم، أو كل فتحة. */
fun due(ctx: Context, b: Banner, shownThisRun: Set<String>): Boolean {
    if (b.id in shownThisRun) return false
    val day = SimpleDateFormat("yyyyMMdd", Locale.US).format(Date())
    val last = ctx.getSharedPreferences("remote", 0).getString("shown_" + b.id, null)
    return when (b.freq) { "always" -> true; "daily" -> last != day; else -> last == null }
}

private fun markShown(ctx: Context, b: Banner) {
    ctx.getSharedPreferences("remote", 0).edit().putString("shown_" + b.id, SimpleDateFormat("yyyyMMdd", Locale.US).format(Date())).apply()
    Remote.stat(ctx, "bv", b.id)
}

private val shownThisRun = HashSet<String>()

/** بانر بوسط الشاشة بحواف دائرية وزر إغلاق تحته. */
@Composable
fun PopupBanner() {
    val ctx = LocalContext.current
    var closed by remember { mutableStateOf(false) }
    val b = remember(Remote.content) { visibleBanners(Remote.content, "popup", now()).firstOrNull { due(ctx, it, shownThisRun) } }
    if (closed || b == null) return
    val img = picture(b.image()) ?: return
    LaunchedEffect(b.id) { markShown(ctx, b) }
    fun close() { shownThisRun.add(b.id); closed = true }
    Dialog(onDismissRequest = { close() }) {
        Column(horizontalAlignment = Alignment.CenterHorizontally) {
            Image(img, "إعلان", Modifier.fillMaxWidth().clip(RoundedCornerShape(28.dp)).clickable { close(); Remote.stat(ctx, "bc", b.id); Remote.run(ctx, b.action) }, contentScale = ContentScale.FillWidth)
            Spacer(Modifier.height(16.dp))
            Box(Modifier.size(44.dp).clip(CircleShape).background(Color.White).clickable { close() }.semantics { contentDescription = "سكّر الإعلان" }, contentAlignment = Alignment.Center) { Icon(Ic.Close, Brand.Ink, 22.dp) }
        }
    }
}

/** بطاقة المناسبة وشريط البانرات بالرئيسية. */
@Composable
fun HomeNews() {
    val ctx = LocalContext.current
    val c = Remote.content
    c.occasions.firstOrNull { live(it.start, it.end, now()) }?.let { o ->
        val color = runCatching { Color(android.graphics.Color.parseColor(o.color)) }.getOrDefault(Brand.SunnyOrange)
        val img = picture(o.image)
        Row(Modifier.fillMaxWidth().padding(top = 14.dp).clip(RoundedCornerShape(24.dp)).background(color).clickable { Remote.run(ctx, o.action) }.padding(14.dp), verticalAlignment = Alignment.CenterVertically) {
            img?.let { Image(it, null, Modifier.size(72.dp).clip(RoundedCornerShape(18.dp)), contentScale = ContentScale.Crop); Spacer(Modifier.width(12.dp)) }
            Text(pick(o.titleAr, o.titleEn), color = Color.White, fontSize = 17.sp, fontWeight = FontWeight.Bold)
        }
    }
    val list = visibleBanners(c, "home", now())
    if (list.isNotEmpty()) {
        val pager = rememberPagerState { list.size }
        LaunchedEffect(list.size) { while (list.size > 1) { kotlinx.coroutines.delay(5000); pager.animateScrollToPage((pager.currentPage + 1) % list.size) } }
        HorizontalPager(pager, Modifier.fillMaxWidth().padding(top = 14.dp).aspectRatio(16f / 7f), pageSpacing = 10.dp) { i ->
            val b = list.getOrNull(i) ?: return@HorizontalPager
            val img = picture(b.image())
            if (img != null) {
                LaunchedEffect(b.id) { if (shownThisRun.add(b.id)) markShown(ctx, b) }
                Image(img, "إعلان", Modifier.fillMaxSize().clip(RoundedCornerShape(24.dp)).clickable { Remote.stat(ctx, "bc", b.id); Remote.run(ctx, b.action) }, contentScale = ContentScale.Crop)
            } else Box(Modifier.fillMaxSize().clip(RoundedCornerShape(24.dp)).background(Brand.SoftPeach))
        }
    }
}

/** الشخصيات والقوالب والدروس المنشورة من الأدمن. */
@Composable
fun PublishedRow(onOpen: (Item) -> Unit) {
    val items = Remote.content.items
    if (items.isEmpty()) return
    Text("جديد من ريشة", Modifier.padding(top = 18.dp, bottom = 10.dp), color = Brand.DeepPurple, fontSize = 18.sp, fontWeight = FontWeight.Bold)
    LazyRow(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
        items(items, key = { it.id }) { it ->
            val img = picture(it.thumb)
            Column(Modifier.width(140.dp).clip(RoundedCornerShape(20.dp)).background(Brand.Card).clickable { onOpen(it) }.padding(8.dp)) {
                Box(Modifier.fillMaxWidth().aspectRatio(1f).clip(RoundedCornerShape(16.dp)).background(Brand.SoftPeach), contentAlignment = Alignment.Center) {
                    if (img != null) Image(img, null, Modifier.fillMaxSize(), contentScale = ContentScale.Crop)
                    else Icon(if (it.kind == "lesson") Ic.Play else Ic.Bone, Brand.VividPurple, 34.dp)
                }
                Text(pick(it.titleAr, it.titleEn), fontSize = 13.sp, fontWeight = FontWeight.SemiBold, maxLines = 1, color = Brand.Charcoal)
                Text(kindName(it.kind), fontSize = 11.sp, color = Brand.Muted)
            }
        }
    }
}

private fun kindName(k: String) = when (k) { "character" -> "شخصية"; "bud" -> "قالب بُعد"; "lesson" -> "درس"; else -> "مثال" }

/** رسالة التحديث ورسالة الصيانة أو التنبيه. */
@Composable
fun ControlDialogs() {
    val ctx = LocalContext.current
    val c = Remote.content
    var closedNotice by remember { mutableStateOf(false) }
    var closedUpdate by remember { mutableStateOf(false) }
    val u = c.update
    val force = u != null && u.on && BuildConfig.VERSION_CODE < u.minCode
    val optional = u != null && u.on && BuildConfig.VERSION_CODE < u.latestCode
    val n = c.notice
    if (u != null && (force || (optional && !closedUpdate))) AlertDialog(
        onDismissRequest = { if (!force) closedUpdate = true }, title = { Text(pick(u.titleAr, u.titleEn)) }, text = { Text(pick(u.bodyAr, u.bodyEn)) },
        confirmButton = { TextButton({ Remote.run(ctx, Action("url", u.url)) }) { Text("حدّث") } },
        dismissButton = if (force) null else { { TextButton({ closedUpdate = true }) { Text("لا، شكراً") } } })
    else if (n != null && n.on && (n.block || !closedNotice)) AlertDialog(
        onDismissRequest = { if (!n.block) closedNotice = true }, title = { Text(pick(n.titleAr, n.titleEn)) }, text = { Text(pick(n.bodyAr, n.bodyEn)) },
        confirmButton = { if (!n.block) TextButton({ closedNotice = true }) { Text("حسناً") } })
}

@Composable
fun LinkRows() {
    val ctx = LocalContext.current
    Remote.content.links.forEach { l -> TextButton({ Remote.run(ctx, Action("url", l.url)) }) { Text(pick(l.titleAr, l.titleEn)) } }
}
