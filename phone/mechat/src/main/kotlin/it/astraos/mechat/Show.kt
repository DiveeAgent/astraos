package it.astraos.mechat

import android.widget.MediaController
import android.widget.VideoView
import androidx.activity.compose.BackHandler
import androidx.compose.animation.core.*
import androidx.compose.foundation.*
import androidx.compose.foundation.gestures.*
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.pager.HorizontalPager
import androidx.compose.foundation.pager.rememberPagerState
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.*
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.rotate
import androidx.compose.ui.graphics.drawscope.translate
import androidx.compose.ui.input.pointer.*
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.drawText
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.unit.dp
import androidx.compose.ui.viewinterop.AndroidView
import kotlinx.coroutines.launch
import java.io.File
import java.util.Random
import kotlin.math.*

/** A picture as large as the screen; the others of the conversation are beside it. */
@Composable fun Large(m: Msg, at: Int) { val k = Hub.talk; val c = LocalContext.current; val all = remember { val l = k?.msgs.orEmpty().filter { it.t == "pic" }.flatMap { x -> x.files.indices.map { x.id to it } }; if ((m.id to at) in l) l else listOf(m.id to at) }; val first = all.indexOf(m.id to at); val page = rememberPagerState(first) { all.size }; val go = rememberCoroutineScope(); val a = remember { Animatable(0f) }; val y = remember { Animatable(0f) }; var bars by remember { mutableStateOf(true) }; var big by remember { mutableStateOf(false) }; val close: () -> Unit = { go.launch { a.animateTo(0f, tween(160)); Hub.large = null } }
    LaunchedEffect(Unit) { a.animateTo(1f, spring(.85f, 480f)) }; BackHandler { close() }; val get = { i: Int -> k?.find(all[i].first) ?: m }; val cm = get(page.currentPage); val cn = all[page.currentPage].second
    Box(Modifier.fillMaxSize().background(Color.Black.copy(alpha = (a.value * (1 - abs(y.value) / 1600f)).coerceIn(0f, 1f))).clickable(remember { MutableInteractionSource() }, null) {}) {
        HorizontalPager(page, Modifier.fillMaxSize().graphicsLayer { val s = (.86f + .14f * a.value) * (1 - abs(y.value) / 4200f); scaleX = s; scaleY = s; alpha = a.value.coerceIn(0f, 1f); translationY = y.value }, pageSpacing = 16.dp, userScrollEnabled = !big, key = { all[it].first + all[it].second }) { i -> val x = get(i); val n = all[i].second; val f = x.files[n]; LaunchedEffect(x.id, n, f.path) { if (f.path.isEmpty() && k != null) Hub.fetch(k.id, x, n) }
            if (f.film && f.path.isNotEmpty()) Film(File(f.path), i == page.currentPage) else Zoomed(i == page.currentPage, { big = it }, { bars = !bars }, { d -> go.launch { y.snapTo(y.value + d) } }, { if (abs(y.value) > 260) close() else go.launch { y.animateTo(0f, spring(.75f, 420f)) } }) { val b = (if (f.path.isNotEmpty() && !f.film) picture(f.path, 2200) else null) ?: f.thumb.ifEmpty { null }?.let { picture(it, 800) }; if (b != null) Image(b, t("Photo"), Modifier.fillMaxSize(), contentScale = ContentScale.Fit); if (f.path.isEmpty()) Ring(40.dp, Color.White, Hub.parts[x.id + n]?.takeIf { it > 0 }) } }
        val dim = Color(0x59000000); androidx.compose.animation.AnimatedVisibility(bars, enter = androidx.compose.animation.fadeIn(), exit = androidx.compose.animation.fadeOut()) { Row(Modifier.fillMaxWidth().background(Brush.verticalGradient(listOf(Color(0x99000000), Color.Transparent))).statusBarsPadding().padding(12.dp), Arrangement.spacedBy(10.dp), Alignment.CenterVertically) { Round("x.bold", t("Close"), 42.dp, dim, Color.White, act = close); Column(Modifier.weight(1f)) { Txt(nameOf(cm.who), 15.5f, 600, Color.White, lines = 1); Txt(fullTime(cm.time), 13f, color = Color(0xccffffff), lines = 1) }
            Round("share-network", t("Share"), 42.dp, dim, Color.White) { Hub.work.execute { val f = k?.let { Hub.file(it.id, cm, cn) }; if (f != null) Hub.ui { shareFile(c, f, cm.files[cn].kind) } } }; Round("floppy-disk", t("Save to the gallery"), 42.dp, dim, Color.White) { Hub.work.execute { val f = k?.let { Hub.file(it.id, cm, cn) }; if (f != null && save(f, cm.files[cn].kind)) Hub.hint(t("Saved")) else Hub.oops(Oops("This file cannot be saved")) } } } } } }
@Composable private fun Film(f: File, on: Boolean) { Box(Modifier.fillMaxSize().padding(vertical = 90.dp), Alignment.Center) { if (on) AndroidView({ c -> VideoView(c).apply { val m = MediaController(c); m.setAnchorView(this); setMediaController(m); setVideoPath(f.path); setOnPreparedListener { start(); m.show(1500) }; setOnErrorListener { _, _, _ -> Hub.oops(Oops("This video cannot be played here. Save it and open it with another app.")); true } } }, Modifier.fillMaxWidth(), onRelease = { it.stopPlayback() }) } }
/** Two fingers, or two taps, and it comes nearer. One finger down and it goes away. */
@Composable private fun Zoomed(on: Boolean, big: (Boolean) -> Unit, tap: () -> Unit, pull: (Float) -> Unit, end: () -> Unit, inside: @Composable BoxScope.() -> Unit) { val go = rememberCoroutineScope(); val z = remember { Animatable(1f) }; var o by remember { mutableStateOf(Offset.Zero) }; LaunchedEffect(on) { if (!on) { z.snapTo(1f); o = Offset.Zero } }
    Box(Modifier.fillMaxSize().pointerInput(Unit) { detectTapGestures(onTap = { tap() }, onDoubleTap = { p -> go.launch { if (z.value > 1.1f) { big(false); z.animateTo(1f, spring(.85f, 420f)); o = Offset.Zero } else { big(true); val to = 2.6f; val c = Offset(size.width / 2f, size.height / 2f); val end = (c - p) * (to - 1); animate(0f, 1f, animationSpec = spring(.85f, 420f)) { v, _ -> go.launch { z.snapTo(1 + (to - 1) * v) }; o = end * v } } } }) }
        .pointerInput(Unit) { awaitEachGesture { awaitFirstDown(false); var down = false; var side = false; while (true) { val e = awaitPointerEvent(); if (e.changes.none { it.pressed }) break; val n = e.changes.count { it.pressed }; val d = e.calculatePan(); if (n > 1 || z.value > 1.02f) { val s = (z.value * e.calculateZoom()).coerceIn(.8f, 6f); val mx = size.width * (s - 1).coerceAtLeast(0f) / 2; val my = size.height * (s - 1).coerceAtLeast(0f) / 2; o = Offset((o.x + d.x).coerceIn(-mx, mx), (o.y + d.y).coerceIn(-my, my)); go.launch { z.snapTo(s) }; big(true); e.changes.forEach { it.consume() } } else if (!side) { if (!down && abs(d.x) > abs(d.y) && abs(d.x) > 1) side = true else if (down || abs(d.y) > 2) { down = true; pull(d.y); e.changes.forEach { it.consume() } } } }; if (down) end(); if (z.value < 1.05f) { o = Offset.Zero; go.launch { z.animateTo(1f) }; big(false) } } }
        .graphicsLayer { scaleX = z.value; scaleY = z.value; translationX = o.x; translationY = o.y }, Alignment.Center) { inside() } }

/** The whole screen celebrates. */
@Composable fun Fete(p: Party, over: () -> Unit) { val secs = when (p.what) { "balloons" -> 6.6f; "confetti" -> 5.4f; "fireworks" -> 7f; "hearts" -> 5.6f; "snow" -> 8.4f; else -> 5f }; var s by remember { mutableFloatStateOf(0f) }; val rnd = remember { Random(p.at) }; val bits = remember { List(when (p.what) { "balloons" -> 26; "confetti" -> 170; "hearts" -> 46; "snow" -> 150; "echo" -> 34; else -> 9 }) { FloatArray(8) { rnd.nextFloat() } } }; LaunchedEffect(Unit) { val from = withFrameNanos { it }; while (s < secs) withFrameNanos { s = (it - from) / 1e9f }; over() }
    val say = rememberTextMeasurer(); val color = tones.text; val words = remember(p) { if (p.what == "echo") say.measure(p.words, style(22f, 600, Color.White), maxLines = 1) else null }
    Canvas(Modifier.fillMaxSize()) { val t = s; val W = size.width; val H = size.height; val d = density; val out = ((secs - t) / .6f).coerceIn(0f, 1f); val paint = listOf(Color(0xffff4f9f), Color(0xffffb020), Color(0xff2f97ff), Color(0xff17b83f), Color(0xff8b3dff), Color(0xffff453a), Color(0xff12c5ce)); for ((i, b) in bits.withIndex()) { val c = paint[(b[0] * 6.99f).toInt()]; when (p.what) {
        "balloons" -> { val u = t - b[1] * 1.9f; if (u > 0) { val r = (26 + 20 * b[2]) * d; val x = W * (.04f + .92f * b[3]) + sin(u * 1.3f + b[4] * 6) * 18 * d; val y = H + r * 2 - u * H * (.27f + .12f * b[5]) * (1 + u * .08f); drawLine(color.copy(alpha = .25f), Offset(x, y + r * 1.2f), Offset(x - sin(u * 2 + b[4] * 6) * 8 * d, y + r * 2.9f), 1.4f * d); drawOval(Brush.radialGradient(listOf(lerp(c, Color.White, .55f), c), Offset(x - r * .32f, y - r * .42f), r * 1.7f), Offset(x - r, y - r * 1.2f), Size(r * 2, r * 2.4f)); drawPath(Path().apply { moveTo(x, y + r * 1.15f); lineTo(x - 5 * d, y + r * 1.36f); lineTo(x + 5 * d, y + r * 1.36f); close() }, c) } }
        "confetti" -> { val u = t - b[1] * .35f; if (u > 0) { val left = i % 2 == 0; val vx = (if (left) 1 else -1) * (.15f + .75f * b[2]) * W * .9f; val vy = -(.75f + .75f * b[3]) * H * .95f; val g = H * .78f; val drag = (1 - exp(-1.5f * u)) / 1.5f; val x = (if (left) -8 * d else W + 8 * d) + vx * drag; val y = H * .72f + vy * drag + g * (u - drag) * .62f; translate(x + sin(u * 4 + b[4] * 6) * 7 * d, y) { rotate(u * (200 + 420 * b[5]) * (if (b[6] > .5f) 1 else -1), Offset.Zero) { val w = (6 + 6 * b[7]) * d; val h = w * .55f * abs(cos(u * 5 + b[4] * 6)).coerceAtLeast(.15f); drawRect(c.copy(alpha = out), Offset(-w / 2, -h / 2), Size(w, h)) } } } }
        "fireworks" -> { val from = i * .62f + b[1] * .25f; val u = t - from; if (u > 0 && u < 2.3f) { val x = W * (.12f + .76f * b[2]); val y = H * (.12f + .38f * b[3]); if (u < .6f) { val q = u / .6f; val yy = mix(H, y, 1 - (1 - q) * (1 - q)); drawLine(Color.White.copy(alpha = .8f), Offset(x, yy), Offset(x, yy + 26 * d * (1 - q)), 2.4f * d, StrokeCap.Round) } else { val q = (u - .6f) / 1.7f; val r = (70 + 90 * b[4]) * d * (1 - (1 - q).pow(3)); val n = 34; for (j in 0 until n) { val w = j * 2 * PI.toFloat() / n + b[5]; val rr = r * (if (j % 2 == 0) 1f else .62f); val px = x + cos(w) * rr; val py = y + sin(w) * rr + q * q * 46 * d; drawCircle((if (j % 2 == 0) c else lerp(c, Color.White, .6f)).copy(alpha = (1 - q) * (1 - q * .3f)), (3.2f - 1.8f * q) * d, Offset(px, py)) } } } }
        "hearts" -> { val u = t - b[1] * 2.4f; if (u > 0) { val z = (9 + 20 * b[2]) * d * min(1f, u * 3); val x = W * (.5f + (b[3] - .5f) * (.25f + u * .34f)) + sin(u * 2.4f + b[4] * 6) * 14 * d; val y = H * .94f - u * H * (.24f + .16f * b[5]); drawPath(heart(x, y, z), lerp(Color(0xffff2d55), Color(0xffff7eb0), b[6]).copy(alpha = (1.2f - u / 3.4f).coerceIn(0f, .95f) * out)) } }
        "snow" -> { val u = t - b[1] * 3f; if (u > 0) { val r = (1.4f + 3.6f * b[2]) * d; val y = -r + u * H * (.13f + .16f * b[2]); val x = W * b[3] + sin(u * (.6f + b[4]) + b[5] * 6) * 22 * d; if (y < H) drawCircle(lerp(Color.White, Color(0xffa9cdf5), if (luminous(color)) 0f else .8f).copy(alpha = (.5f + .45f * b[6]) * out), r, Offset(x, y)) } }
        "echo" -> { val u = t - b[1] * 2.6f; if (u > 0 && words != null) { val q = u / 2.3f; if (q < 1) { val z = .45f + .85f * b[2]; val w = words.size.width * z + 26 * d; val h = words.size.height * z + 14 * d; val x = W * b[3] - w / 2; val y = H * (1.02f - q * (.75f + .5f * b[4])); val a = sin(q * PI.toFloat()).pow(.6f); drawRoundRect(GREEN.copy(alpha = .85f * a), Offset(x, y), Size(w, h), androidx.compose.ui.geometry.CornerRadius(h / 2)); translate(x + 13 * d, y + 7 * d) { drawContext.transform.scale(z, z, Offset.Zero); drawText(words, alpha = a) } } } }
    } } } }
private fun luminous(c: Color) = c.red + c.green + c.blue > 1.5f
private fun heart(x: Float, y: Float, z: Float) = Path().apply { moveTo(x, y + z * .9f); cubicTo(x - z * 1.5f, y - z * .1f, x - z * .8f, y - z * 1.15f, x, y - z * .35f); cubicTo(x + z * .8f, y - z * 1.15f, x + z * 1.5f, y - z * .1f, x, y + z * .9f); close() }
