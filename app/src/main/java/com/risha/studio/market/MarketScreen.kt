package com.risha.studio.market

import androidx.activity.compose.BackHandler
import androidx.compose.animation.*
import androidx.compose.animation.core.*
import androidx.compose.foundation.*
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.gestures.horizontalDrag
import androidx.compose.foundation.gestures.awaitHorizontalTouchSlopOrCancellation
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.grid.*
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.*
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.rotate
import androidx.compose.ui.graphics.drawscope.scale
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.input.pointer.positionChange
import androidx.compose.ui.layout.boundsInRoot
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.*
import com.risha.studio.home.ProjectEntry
import com.risha.studio.home.ProjectStore
import com.risha.studio.ui.*
import com.risha.studio.ui.AlertDialog
import com.risha.studio.ui.Icon
import com.risha.studio.ui.Text
import kotlinx.coroutines.delay
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlin.math.PI
import kotlin.math.abs
import kotlin.math.cos
import kotlin.math.roundToInt
import kotlin.math.sin

private val InkText = Color(0xFF1B2430)

/** ساعة وحدة لكل الشخصيات: تدق ١٢ مرة بالثانية، وتنقرا وقت الرسم بس، فالقائمة ما تنبني من جديد. */
@Composable
private fun rememberTick(): IntState {
    val t = remember { mutableIntStateOf(0) }
    LaunchedEffect(Unit) { var t0 = 0L; while (true) withFrameNanos { n -> if (t0 == 0L) t0 = n; val k = ((n - t0) / 83_333_333L).toInt(); if (k != t.intValue) t.intValue = k } }
    return t
}

@Composable
private fun rememberSheet(s: Sheet?): ImageBitmap? {
    val ctx = LocalContext.current
    return produceState(s?.let { Market.cached(it)?.asImageBitmap() }, s) { if (s != null && value == null) value = withContext(Dispatchers.IO) { Market.bitmap(ctx, s)?.asImageBitmap() } }.value
}

/** يرسم خلية من الورقة داخل مستطيل، واقفة على حافته السفلى. */
private fun DrawScope.cell(b: ImageBitmap, s: Sheet, i: Int, box: Rect, alpha: Float = 1f) {
    val k = b.width / (s.w * s.cols).toFloat(); val w = s.w * k; val h = s.h * k
    val f = minOf(box.width / s.w, box.height / s.h); val dw = s.w * f; val dh = s.h * f
    drawImage(b, IntOffset((i % s.cols * w).roundToInt(), (i / s.cols * h).roundToInt()), IntSize(w.toInt(), h.toInt()),
        IntOffset((box.center.x - dw / 2).roundToInt(), (box.bottom - dh).roundToInt()), IntSize(dw.roundToInt(), dh.roundToInt()), alpha = alpha, filterQuality = FilterQuality.Medium)
}
/** رايح راجع: اللقطة تعيد بدون قفزة. */
private fun pingPong(t: Int, n: Int): Int { if (n < 2) return 0; val p = t % (2 * n - 2); return if (p < n) p else 2 * n - 2 - p }

/** ديكور الشخصية: سما، شمس بعيدة، وتلّين من لونها. */
private fun DrawScope.stage(i: Item, shift: Float = 0f) {
    val sky = Color(i.sky); val g = Color(i.ground); val w = size.width; val h = size.height
    drawRect(sky)
    drawCircle(Color.White.copy(alpha = 0.42f), w * 0.33f, Offset(w * 0.62f + shift * 0.4f, h * 0.40f))
    drawOval(lerp(sky, g, 0.45f), Offset(-w * 0.35f + shift * 0.7f, h * 0.70f), Size(w * 1.2f, h * 0.55f))
    drawOval(g, Offset(-w * 0.15f + shift, h * 0.80f), Size(w * 1.45f, h * 0.6f))
}

private class Flight(val item: Item, val from: Rect, val key: Long)

@Composable
fun MarketScreen(store: ProjectStore, onClose: (() -> Unit)? = null) {
    val ctx = LocalContext.current; val scope = rememberCoroutineScope()
    remember { Market.load(ctx) } // ملف صغير: القائمة جاهزة من أول رسمة، بلا وميض «فارغ»
    val tick = rememberTick()
    var kind by remember { mutableStateOf("") }
    var open by remember { mutableStateOf<Pair<Item, Rect>?>(null) }
    var cart by remember { mutableStateOf(false) }
    var sell by remember { mutableStateOf(false) }
    val flights = remember { mutableStateListOf<Flight>() }
    var root by remember { mutableStateOf(Rect.Zero) }
    var basket by remember { mutableStateOf(Rect.Zero) }
    val shake = remember { Animatable(0f) }
    val gulp = remember { Animatable(1f) }
    fun buy(i: Item, from: Rect) { flights += Flight(i, from, System.nanoTime()) }

    Box(Modifier.fillMaxSize().background(Brand.Cream).onGloballyPositioned { root = it.boundsInRoot() }) {
        val list = Market.items.filter { kind.isEmpty() || it.kind == kind }
        LazyVerticalGrid(GridCells.Adaptive(156.dp), Modifier.fillMaxSize(), contentPadding = PaddingValues(start = 16.dp, end = 16.dp, top = 12.dp, bottom = 96.dp),
            horizontalArrangement = Arrangement.spacedBy(12.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
            item(span = { GridItemSpan(maxLineSpan) }, key = "head") {
                Column {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        if (onClose != null) ToolButton(Ic.Back, "رجوع", onClick = onClose)
                        Text("قسم الفنانين", style = MaterialTheme.typography.headlineLarge, color = Brand.DeepPurple, modifier = Modifier.weight(1f))
                        Box(Modifier.clip(feather(14)).background(Brand.Surface).border(1.dp, Brand.Line, feather(14)).press { sell = true }.padding(horizontal = 14.dp, vertical = 9.dp)) { Text("بيع شخصيتك", fontWeight = FontWeight.Bold, fontSize = 13.sp, color = Brand.DeepPurple) }
                        Spacer(Modifier.width(60.dp))
                    }
                    Text("شخصيات بعظام جاهزة للتحريك. القسم تجريبي: ماكو دفع حقيقي هسه.", color = Brand.Muted, fontSize = 13.sp)
                    Row(Modifier.padding(top = 10.dp).horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        listOf("" to "الكل", "Animal" to "حيوانات", "Person" to "ناس", "Creature" to "مخلوقات").forEach { (k, l) ->
                            val on = kind == k; val c by animateColorAsState(if (on) Brand.DeepPurple else Brand.Surface, label = "k")
                            Text(l, color = if (on) Brand.Cream else Brand.DeepPurple, fontWeight = FontWeight.Bold, fontSize = 13.sp, modifier = Modifier.clip(RoundedCornerShape(50)).background(c).clickable { kind = k }.padding(horizontal = 16.dp, vertical = 8.dp))
                        }
                    }
                }
            }
            itemsIndexed(list, key = { _, i -> "$kind:${i.id}" }) { n, i -> ItemCard(i, tick, Modifier.arrive(n), hidden = open?.first?.id == i.id, onOpen = { open = i to it }) { buy(i, it) } }
            if (Market.items.isEmpty()) item(span = { GridItemSpan(maxLineSpan) }) { Text("ماكو شخصيات معروضة بهالنسخة. تكدر تعرض شخصيتك إنت.", color = Brand.Muted, modifier = Modifier.padding(top = 40.dp)) }
        }

        open?.let { (i, r) -> key(i.id) { Detail(i, tick, Rect(r.left - root.left, r.top - root.top, r.right - root.left, r.bottom - root.top), onClose = { open = null }, onRemove = { open = null; Market.unpublish(ctx, i.id) }) { buy(i, it) } } }

        // السلة: ثابتة فوق كل شي حتى الشخصيات تلگاها وين ما كنت
        Box(Modifier.align(Alignment.TopEnd).padding(top = 8.dp, end = 12.dp).size(52.dp).onGloballyPositioned { basket = it.boundsInRoot() }
            .graphicsLayer { rotationZ = shake.value; scaleX = gulp.value; scaleY = 2f - gulp.value; transformOrigin = TransformOrigin(0.5f, 1f) }
            .semantics { contentDescription = "السلة" }.clip(feather(18)).background(Brand.SunnyOrange).clickable { cart = true }, contentAlignment = Alignment.Center) { Icon(Ic.Basket, Color.White, 26.dp) }
        AnimatedVisibility(Market.count > 0, Modifier.align(Alignment.TopEnd).padding(top = 3.dp, end = 6.dp), enter = scaleIn(spring(0.4f, 500f)), exit = scaleOut()) {
            Box(Modifier.defaultMinSize(22.dp, 22.dp).clip(CircleShape).background(Brand.Yolk).border(2.dp, Brand.Cream, CircleShape).padding(horizontal = 5.dp), contentAlignment = Alignment.Center) {
                AnimatedContent(Market.count, transitionSpec = { (slideInVertically { it } + fadeIn()) togetherWith (slideOutVertically { -it } + fadeOut()) }, label = "n") { Text("$it", color = InkText, fontWeight = FontWeight.Bold, fontSize = 11.sp) }
            }
        }

        flights.toList().forEach { f -> key(f.key) {
            FlyToBasket(f, tick, root, basket) {
                flights.remove(f); Market.add(ctx, f.item.id)
                scope.launch { gulp.snapTo(1.28f); gulp.animateTo(1f, spring(0.32f, 420f)) }
                scope.launch { shake.snapTo(-13f); shake.animateTo(0f, spring(0.22f, 520f)) }
            }
        } }

        AnimatedVisibility(cart, enter = slideInVertically(spring(0.86f, 380f)) { it } + fadeIn(), exit = slideOutVertically(tween(240)) { it } + fadeOut()) { CartPage(tick) { cart = false } }
    }
    if (sell) SellDialog(store) { sell = false }
}

/** دخول البطاقات وحدة ورا وحدة: ترتفع وتكبر خفيف، بأول فتح وبكل تبديل قسم. */
@Composable
private fun Modifier.arrive(n: Int): Modifier {
    val p = remember { Animatable(0f) }
    LaunchedEffect(Unit) { delay((n % 6) * 55L); p.animateTo(1f, spring(0.72f, 300f)) }
    return graphicsLayer { val v = p.value; alpha = v.coerceIn(0f, 1f); translationY = (1f - v) * 46.dp.toPx(); val k = 0.93f + 0.07f * v; scaleX = k; scaleY = k }
}

@Composable
private fun ItemCard(i: Item, tick: IntState, modifier: Modifier, hidden: Boolean, onOpen: (Rect) -> Unit, onAdd: (Rect) -> Unit) {
    val b = rememberSheet(i.loop); var at by remember { mutableStateOf(Rect.Zero) }
    Column(modifier.graphicsLayer { alpha = if (hidden) 0f else 1f }.clip(feather(24)).background(Brand.Surface)) {
        Box(Modifier.fillMaxWidth().aspectRatio(0.92f).onGloballyPositioned { at = it.boundsInRoot() }.press { onOpen(at) }.semantics { contentDescription = i.name }.clip(feather(24))) {
            Canvas(Modifier.fillMaxSize()) {
                stage(i)
                if (b != null) cell(b, i.loop, pingPong(tick.intValue + i.id.hashCode().mod(24), i.loop.n), Rect(size.width * 0.07f, size.height * 0.10f, size.width * 0.93f, size.height * 0.93f))
            }
            if (i.full) Text("360°", color = InkText, fontSize = 11.sp, fontWeight = FontWeight.Bold, modifier = Modifier.align(Alignment.TopStart).padding(10.dp).clip(RoundedCornerShape(50)).background(Color.White.copy(alpha = 0.72f)).padding(horizontal = 9.dp, vertical = 2.dp))
        }
        Row(Modifier.fillMaxWidth().padding(start = 12.dp, end = 8.dp, top = 8.dp, bottom = 8.dp), verticalAlignment = Alignment.CenterVertically) {
            Column(Modifier.weight(1f)) {
                Text(i.name, style = TextStyle(fontFamily = Display, fontSize = 17.sp, lineHeight = 19.sp), color = Brand.Charcoal, maxLines = 2, overflow = TextOverflow.Ellipsis)
                Text("$${i.price}", fontSize = 14.sp, fontWeight = FontWeight.Bold, color = Brand.SunnyOrange)
            }
            Box(Modifier.size(42.dp).press { onAdd(at) }.semantics { contentDescription = "ضيف ${i.name} للسلة" }.clip(feather(14)).background(Brand.DeepPurple), contentAlignment = Alignment.Center) { Icon(Ic.Plus, Brand.Cream, 20.dp) }
        }
    }
}

/** الشخصية تنكبس، تنط، وتطير بقوس للسلة وتدخلها، ووراها نتف ريش. */
@Composable
private fun FlyToBasket(f: Flight, tick: IntState, root: Rect, basket: Rect, onLand: () -> Unit) {
    val b = rememberSheet(f.item.loop); val p = remember { Animatable(0f) }
    LaunchedEffect(Unit) { p.animateTo(1f, tween(980, easing = LinearEasing)); onLand() }
    Canvas(Modifier.fillMaxSize()) {
        val t = p.value; val img = b ?: return@Canvas
        val a = f.from.translate(-root.left, -root.top); val z = basket.translate(-root.left, -root.top)
        val s = f.item.loop; val h0 = a.height * 0.83f; val w0 = h0 * s.w / s.h
        val start = Offset(a.center.x, a.bottom - a.height * 0.07f)
        val crouch = (t / 0.16f).coerceIn(0f, 1f); val fly = ((t - 0.16f) / 0.84f).coerceIn(0f, 1f)
        val e = fly * fly * (3 - 2 * fly)
        val end = Offset(z.center.x, z.center.y + z.height * 0.18f)
        val top = Offset(start.x * 0.3f + end.x * 0.7f, minOf(end.y, start.y - h0 * 0.5f)) // القوس يبقى داخل الشاشة
        fun q(u: Float) = Offset((1 - u) * (1 - u) * start.x + 2 * u * (1 - u) * top.x + u * u * end.x, (1 - u) * (1 - u) * start.y + 2 * u * (1 - u) * top.y + u * u * end.y)
        val at = q(e); val k = lerp(1f, 0.16f, e)
        val sq = if (fly == 0f) 1f - 0.22f * sin(crouch * PI.toFloat()) else 1f + 0.18f * sin((fly * 3f).coerceAtMost(1f) * PI.toFloat())
        // نتف ريش تتساقط على الطريق
        for (n in 0 until 9) {
            val u = n / 9f * 0.8f; val age = fly - u; if (age <= 0f || age > 0.42f) continue
            val o = q(u * u * (3 - 2 * u)); val y = o.y - h0 * 0.3f * (1 - u) + age * 190.dp.toPx(); val x = o.x + sin(n * 2.4f + age * 13f) * 16.dp.toPx()
            rotate(n * 47f + age * 260f, Offset(x, y)) { drawOval(if (n % 2 == 0) Color(f.item.ground) else Brand.Yolk, Offset(x - 9.dp.toPx(), y - 3.dp.toPx()), Size(18.dp.toPx(), 6.dp.toPx()), alpha = 1f - age / 0.42f) }
        }
        val dir = if (end.x > start.x) 1f else -1f
        rotate(dir * (-16f * sin(e * PI.toFloat()) + 24f * e * e), at) { scale(k * (2f - sq).coerceIn(0.8f, 1.25f), k * sq, at) {
            cell(img, s, pingPong(tick.intValue * 2, s.n), Rect(at.x - w0 / 2, at.y - h0, at.x + w0 / 2, at.y))
        } }
    }
}

/** صفحة الشخصية: تكبر من البطاقة نفسها، وتلفها بإصبعك لكل الاتجاهات. */
@Composable
private fun Detail(i: Item, tick: IntState, from: Rect, onClose: () -> Unit, onRemove: () -> Unit, onAdd: (Rect) -> Unit) {
    val scope = rememberCoroutineScope(); val p = remember { Animatable(0f) }
    val loop = rememberSheet(i.loop); val turn = rememberSheet(i.turn)
    val yaw = remember { Animatable(0f) }; var turning by remember { mutableStateOf(false) }
    var at by remember { mutableStateOf(Rect.Zero) }
    fun close() { scope.launch { p.animateTo(0f, tween(260, easing = FastOutSlowInEasing)); onClose() } }
    LaunchedEffect(Unit) { p.animateTo(1f, spring(0.82f, 330f)) }
    BackHandler { close() }
    BoxWithConstraints(Modifier.fillMaxSize()) {
        val W = constraints.maxWidth.toFloat(); val H = constraints.maxHeight.toFloat(); val d = androidx.compose.ui.platform.LocalDensity.current
        val wide = W > H
        Box(Modifier.fillMaxSize().graphicsLayer { alpha = p.value.coerceIn(0f, 1f) }.background(Color(i.sky)).pointerInput(Unit) { detectTapGestures { } })
        val stageH = if (wide) H else H * 0.64f; val stageW = if (wide) W * 0.56f else W
        // المسرح يكبر من مكان البطاقة: تحويل بالرسم بس، فما يعيد حساب أي تخطيط
        Canvas(Modifier.size(with(d) { stageW.toDp() }, with(d) { stageH.toDp() }).onGloballyPositioned { at = it.boundsInRoot() }.graphicsLayer {
            val e = p.value; transformOrigin = TransformOrigin(0f, 0f)
            scaleX = lerp(from.width / stageW, 1f, e); scaleY = lerp(from.height / stageH, 1f, e); translationX = lerp(from.left, 0f, e); translationY = lerp(from.top, 0f, e)
        }.then(if (i.turn == null) Modifier else Modifier.pointerInput(Unit) {
            awaitEachGesture {
                val down = awaitFirstDown(); val c = awaitHorizontalTouchSlopOrCancellation(down.id) { ch, _ -> ch.consume() } ?: return@awaitEachGesture
                turning = true; var v = 0f
                horizontalDrag(c.id) { ch -> v = ch.positionChange().x; ch.consume(); scope.launch { yaw.snapTo(yaw.value + v / size.width * 11f) } }
                scope.launch { yaw.animateDecay(v / size.width * 11f * 40f, exponentialDecay(2.2f)); yaw.animateTo(yaw.value.roundToInt().toFloat(), spring(0.7f, 300f)) }
            }
        })) {
            stage(i, if (turning) sin(yaw.value * PI.toFloat() / 4f) * size.width * 0.05f else 0f)
            val box = Rect(size.width * 0.06f, size.height * 0.14f, size.width * 0.94f, size.height * 0.92f)
            if (turning && turn != null) cell(turn, i.turn!!, yaw.value.roundToInt().mod(8), box)
            else if (loop != null) cell(loop, i.loop, pingPong(tick.intValue, i.loop.n), box)
        }
        Box(Modifier.padding(10.dp).align(Alignment.TopStart).size(46.dp).graphicsLayer { alpha = p.value.coerceIn(0f, 1f) }.clip(feather(16)).background(Color.White.copy(alpha = 0.8f)).clickable { close() }, contentAlignment = Alignment.Center) { Icon(Ic.Back, InkText, 22.dp) }
        Column((if (wide) Modifier.align(Alignment.CenterEnd).fillMaxHeight().width(with(d) { (W - stageW).toDp() }).padding(top = 60.dp) else Modifier.align(Alignment.BottomCenter).fillMaxWidth().height(with(d) { (H - stageH).toDp() } + 22.dp))
            .graphicsLayer { translationY = (1f - p.value) * 160.dp.toPx(); alpha = p.value.coerceIn(0f, 1f) }.clip(RoundedCornerShape(topStart = 28.dp, topEnd = 28.dp)).background(Brand.Card).verticalScroll(rememberScrollState()).padding(20.dp)) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text(i.name, style = TextStyle(fontFamily = Display, fontSize = 30.sp, lineHeight = 33.sp), color = Brand.DeepPurple, modifier = Modifier.weight(1f))
                Text("$${i.price}", style = TextStyle(fontFamily = Display, fontSize = 30.sp), color = Brand.SunnyOrange)
            }
            Text(if (i.turn != null) "اسحب على الشخصية حتى تلفها ٣٦٠ درجة" else if (i.mine) "معروضة على جهازك بس، ما انرسلت لأي مكان" else "مرسومة من جهة وحدة", fontSize = 13.sp, color = Brand.Muted)
            Row(Modifier.padding(vertical = 14.dp), horizontalArrangement = Arrangement.spacedBy(26.dp)) {
                listOf("${i.bones}" to "عظمة", "${i.layers}" to "طبقة", (if (i.full) "8" else "1") to "اتجاه").forEach { (n, l) -> Column { Text(n, style = TextStyle(fontFamily = Display, fontSize = 24.sp), color = Brand.Charcoal); Text(l, fontSize = 12.sp, color = Brand.Muted) } }
            }
            Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                Box(Modifier.weight(1f).height(54.dp).press { turning = false; onAdd(at) }.clip(feather(20)).background(Brand.SunnyOrange), contentAlignment = Alignment.Center) { Text("ضيف للسلة", color = Color.White, fontWeight = FontWeight.Bold, fontSize = 16.sp) }
                if (i.mine) Box(Modifier.height(54.dp).press { onRemove() }.clip(feather(20)).border(1.dp, Brand.Line, feather(20)).padding(horizontal = 18.dp), contentAlignment = Alignment.Center) { Text("شيلها من العرض", color = Brand.RoosterRed, fontWeight = FontWeight.Bold, fontSize = 14.sp) }
            }
        }
    }
}

@Composable
private fun CartPage(tick: IntState, onClose: () -> Unit) {
    val ctx = LocalContext.current; var done by remember { mutableStateOf<Order?>(null) }; var bye by remember { mutableStateOf<List<Item>>(emptyList()) }
    BackHandler { onClose() }
    Column(Modifier.fillMaxSize().background(Brand.Cream).pointerInput(Unit) { detectTapGestures { } }.padding(horizontal = 16.dp)) {
        Row(Modifier.padding(top = 10.dp, bottom = 8.dp), verticalAlignment = Alignment.CenterVertically) {
            ToolButton(Ic.Back, "رجوع", onClick = onClose); Text("سلتي", style = MaterialTheme.typography.headlineLarge, color = Brand.DeepPurple)
        }
        val lines = Market.items.filter { it.id in Market.cart }
        when {
            done != null -> Parade(done!!, bye, tick, onClose)
            lines.isEmpty() -> Empty(onClose)
            else -> {
                LazyColumn(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(10.dp)) {
                    items(lines, key = { it.id }) { i ->
                        val b = rememberSheet(i.loop); val n = Market.cart[i.id] ?: 0
                        Row(Modifier.animateItem().fillMaxWidth().clip(feather(20)).background(Brand.Surface).padding(10.dp), verticalAlignment = Alignment.CenterVertically) {
                            Canvas(Modifier.size(82.dp).clip(feather(16))) { stage(i); if (b != null) cell(b, i.loop, pingPong(tick.intValue, i.loop.n), Rect(size.width * 0.08f, size.height * 0.1f, size.width * 0.92f, size.height * 0.94f)) }
                            Column(Modifier.weight(1f).padding(horizontal = 12.dp)) {
                                Text(i.name, style = TextStyle(fontFamily = Display, fontSize = 18.sp), color = Brand.Charcoal, maxLines = 1, overflow = TextOverflow.Ellipsis)
                                Row(verticalAlignment = Alignment.CenterVertically) {
                                    Step(Ic.Minus, "ناقص") { Market.set(ctx, i.id, n - 1) }
                                    AnimatedContent(n, transitionSpec = { val up = targetState > initialState; (slideInVertically { if (up) it else -it } + fadeIn()) togetherWith (slideOutVertically { if (up) -it else it } + fadeOut()) }, label = "q") { Text("$it", fontWeight = FontWeight.Bold, fontSize = 16.sp, modifier = Modifier.width(34.dp), textAlign = androidx.compose.ui.text.style.TextAlign.Center) }
                                    Step(Ic.Plus, "زايد") { Market.set(ctx, i.id, n + 1) }
                                }
                            }
                            Column(horizontalAlignment = Alignment.End) {
                                ToolButton(Ic.Trash, "حذف", tint = Brand.RoosterRed) { Market.set(ctx, i.id, 0) }
                                Text("$${i.price * n}", fontWeight = FontWeight.Bold, color = Brand.DeepPurple)
                            }
                        }
                    }
                }
                Column(Modifier.padding(vertical = 12.dp).fillMaxWidth().clip(feather(24)).background(Brand.Ink).padding(18.dp)) {
                    Row { Text("عدد الشخصيات", color = Color(0xFFB7C2CC), modifier = Modifier.weight(1f)); Text("${Market.count}", color = Color.White) }
                    Row(Modifier.padding(top = 4.dp, bottom = 12.dp), verticalAlignment = Alignment.CenterVertically) {
                        Text("المجموع", color = Color.White, fontWeight = FontWeight.Bold, modifier = Modifier.weight(1f))
                        val t by animateIntAsState(Market.total, tween(420), label = "t"); Text("$$t", color = Brand.Yolk, style = TextStyle(fontFamily = Display, fontSize = 30.sp))
                    }
                    Box(Modifier.fillMaxWidth().height(54.dp).press { bye = lines; done = Market.checkout(ctx) }.clip(feather(18)).background(Brand.Yolk), contentAlignment = Alignment.Center) { Text("أكّد الطلب التجريبي", color = InkText, fontWeight = FontWeight.Bold, fontSize = 16.sp) }
                    Text("تجريبي: ما ينسحب أي مبلغ، والطلب ينحفظ على جهازك بس.", color = Color(0xFFB7C2CC), fontSize = 12.sp, modifier = Modifier.padding(top = 8.dp))
                }
            }
        }
        if (done == null && Market.orders.isNotEmpty() && lines.isEmpty()) {
            val f = remember { java.text.SimpleDateFormat("yyyy/MM/dd", java.util.Locale.US) }
            Text("طلباتك السابقة", fontWeight = FontWeight.Bold, color = Brand.DeepPurple, modifier = Modifier.padding(vertical = 6.dp))
            Market.orders.take(4).forEach { o -> Text("${o.no} · ${f.format(java.util.Date(o.at))} · $${o.total} · ${o.names.joinToString("، ")}", fontSize = 13.sp, color = Brand.Muted, maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.padding(bottom = 6.dp)) }
            Spacer(Modifier.height(16.dp))
        }
    }
}

@Composable
private fun Step(ic: Ic, l: String, go: () -> Unit) = Box(Modifier.size(38.dp).press(onClick = go).semantics { contentDescription = l }.clip(feather(12)).background(Brand.SoftPeach), contentAlignment = Alignment.Center) { Icon(ic, Brand.DeepPurple, 16.dp) }

@Composable
private fun ColumnScope.Empty(onClose: () -> Unit) = Column(Modifier.weight(1f).fillMaxWidth(), horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.Center) {
    val sway by rememberInfiniteTransition(label = "e").animateFloat(-5f, 5f, infiniteRepeatable(tween(1500, easing = FastOutSlowInEasing), RepeatMode.Reverse), label = "s")
    Box(Modifier.size(128.dp).graphicsLayer { rotationZ = sway; transformOrigin = TransformOrigin(0.5f, 0f) }.clip(feather(44)).background(Brand.SoftPeach), contentAlignment = Alignment.Center) { Icon(Ic.Basket, Brand.DeepPurple, 62.dp) }
    Text("السلة فارغة", style = MaterialTheme.typography.headlineMedium, color = Brand.DeepPurple, modifier = Modifier.padding(top = 16.dp))
    Text("اضغط + على أي شخصية وشوفها تنط بيها", color = Brand.Muted, fontSize = 14.sp)
    Box(Modifier.padding(top = 18.dp).press(onClick = onClose).clip(feather(18)).background(Brand.DeepPurple).padding(horizontal = 26.dp, vertical = 14.dp)) { Text("رجوع للشخصيات", color = Brand.Cream, fontWeight = FontWeight.Bold) }
}

/** بعد التأكيد: الشخصيات تطلع من السلة وتمر نطّة نطّة. */
@Composable
private fun ColumnScope.Parade(o: Order, l: List<Item>, tick: IntState, onClose: () -> Unit) {
    val p = remember { Animatable(0f) }; LaunchedEffect(Unit) { p.animateTo(1f, tween(900 + l.size * 260, easing = LinearOutSlowInEasing)) }
    val imgs = l.take(6).map { it to rememberSheet(it.loop) }
    Column(Modifier.weight(1f).fillMaxWidth(), horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.Center) {
        Canvas(Modifier.fillMaxWidth().height(230.dp).clipToBounds()) {
            val n = imgs.size; val w = size.width / maxOf(n, 3)
            imgs.forEachIndexed { i, (it, b) -> if (b != null) {
                val u = (p.value * (1f + n * 0.18f) - i * 0.18f).coerceIn(0f, 1f); val x1 = size.width / 2 + (i - (n - 1) / 2f) * w
                val x = lerp(size.width + w, x1, u); val hop = abs(sin(u * PI.toFloat() * 5)) * (1 - u) * 60.dp.toPx() + (if (u >= 1f) abs(sin(tick.intValue * 0.5f + i)) * 5.dp.toPx() else 0f)
                drawOval(Color(0x22000000), Offset(x - w * 0.3f, size.height - 14.dp.toPx()), Size(w * 0.6f, 10.dp.toPx()))
                cell(b, it.loop, pingPong(tick.intValue + i * 5, it.loop.n), Rect(x - w * 0.62f, 20.dp.toPx() - hop, x + w * 0.62f, size.height - 10.dp.toPx() - hop))
            } }
        }
        Text("انحفظ الطلب رقم ${o.no}", style = MaterialTheme.typography.headlineMedium, color = Brand.DeepPurple, modifier = Modifier.padding(top = 14.dp))
        Text("المجموع $${o.total}. هذا طلب تجريبي: ما انسحب أي مبلغ وما انفتح أي ملف.", color = Brand.Muted, fontSize = 13.sp)
        Box(Modifier.padding(top = 18.dp).press(onClick = onClose).clip(feather(18)).background(Brand.SunnyOrange).padding(horizontal = 30.dp, vertical = 14.dp)) { Text("رجوع للشخصيات", color = Color.White, fontWeight = FontWeight.Bold) }
    }
}

private val skies = listOf(0xFFBFE3D0L to 0xFF7CBF9EL, 0xFFCFE4F2L to 0xFF86B6D6L, 0xFFFFDFA3L to 0xFFEDB04FL, 0xFFFBD0D3L to 0xFFE58E96L, 0xFFD9CCF0L to 0xFFA58BD0L, 0xFFFFD0B8L to 0xFFF09A73L)

@Composable
private fun SellDialog(store: ProjectStore, onDismiss: () -> Unit) {
    val ctx = LocalContext.current; val scope = rememberCoroutineScope()
    val list = remember { store.list() }
    var pick by remember { mutableStateOf<ProjectEntry?>(null) }; var name by remember { mutableStateOf("") }; var price by remember { mutableStateOf("10") }
    var sky by remember { mutableIntStateOf(0) }; var kind by remember { mutableStateOf("Animal") }
    var prog by remember { mutableStateOf<Float?>(null) }; var err by remember { mutableStateOf<String?>(null) }
    AlertDialog(properties = WritingDialog, modifier = Modifier.tapHidesKeyboard(), onDismissRequest = { if (prog == null) onDismiss() }, title = { Text("بيع شخصيتك") }, text = {
        Column(Modifier.heightIn(max = 460.dp).verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            Text("تنعرض على جهازك بس لحد ما ينفتح البيع الحقيقي. ملف الشخصية يبقى عندك.", fontSize = 12.sp, color = Brand.Muted)
            if (list.isEmpty()) Text("ماكو مشاريع بعد: ارسم شخصيتك أول.")
            Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                list.take(40).forEach { e -> val bmp = remember(e.file.path) { store.thumb(e)?.asImageBitmap() }; val on = pick?.file == e.file
                    Column(Modifier.width(92.dp).clip(feather(14)).background(if (on) Brand.SunnyOrange.copy(alpha = 0.18f) else Brand.SoftPeach).border(if (on) 2.dp else 0.dp, if (on) Brand.SunnyOrange else Color.Transparent, feather(14)).clickable { pick = e }.padding(6.dp)) {
                        if (bmp != null) Image(bmp, null, Modifier.fillMaxWidth().height(64.dp)) else Box(Modifier.height(64.dp))
                        Text(e.name, fontSize = 11.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
                    } }
            }
            OutlinedTextField(name, { name = it.take(28) }, singleLine = true, label = { Text("الاسم بالإنكليزي") })
            OutlinedTextField(price, { price = it.filter(Char::isDigit).take(3) }, singleLine = true, label = { Text("السعر بالدولار") })
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) { skies.forEachIndexed { k, (a, g) -> Canvas(Modifier.size(38.dp).clip(feather(12)).border(if (k == sky) 3.dp else 1.dp, if (k == sky) Brand.DeepPurple else Brand.Line, feather(12)).clickable { sky = k }) { drawRect(Color(a)); drawOval(Color(g), Offset(-size.width * 0.2f, size.height * 0.62f), Size(size.width * 1.4f, size.height)) } } }
            Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) { listOf("Animal" to "حيوان", "Person" to "شخص", "Creature" to "مخلوق").forEach { (k, l) -> FilterChip(kind == k, { kind = k }, { Text(l, fontSize = 12.sp) }) } }
            prog?.let { LinearProgressIndicator({ it }, Modifier.fillMaxWidth(), color = Brand.SunnyOrange) }
            err?.let { Text(it, color = Brand.RoosterRed, fontSize = 13.sp) }
        }
    }, confirmButton = { TextButton({ val e = pick ?: return@TextButton; err = null; prog = 0f
        scope.launch { val r = withContext(Dispatchers.Default) { runCatching { Market.publish(ctx, e.file, name, price.toIntOrNull() ?: 10, skies[sky].first, skies[sky].second, kind) { prog = it } } }
            prog = null; r.onSuccess { withContext(Dispatchers.IO) { Market.load(ctx) }; onDismiss() }.onFailure { err = it.message ?: "ما گدرت أعرضها" } }
    }, enabled = pick != null && prog == null) { Text("اعرضها") } }, dismissButton = { TextButton(onDismiss, enabled = prog == null) { Text("إلغاء") } })
}

private fun lerp(a: Float, b: Float, t: Float) = a + (b - a) * t
