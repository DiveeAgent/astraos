package it.astraos.my

import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.*
import androidx.compose.foundation.*
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.composed
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.*
import androidx.compose.ui.graphics.drawscope.scale
import androidx.compose.ui.graphics.vector.PathParser
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.semantics.*
import androidx.compose.ui.text.ExperimentalTextApi
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.Font
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontVariation
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.text.input.VisualTransformation
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.sp
import kotlinx.coroutines.launch

/** The accent, as it is on the buttons of the computer. */
val PINK = Color(0xffe8097c); val GREEN = Color(0xff37ad68); val RED = Color(0xffe5534b)
/** The colours of astraOS, by day and by night. */
class Tones(val dark: Boolean) {
    val back = if (dark) Color(0xff161618) else Color(0xfff2f2f5); val text = if (dark) Color(0xfff5f5f7) else Color(0xff1a1a1e); val dim = text.copy(alpha = if (dark) .60f else .62f); val faint = text.copy(alpha = .34f)
    val card = if (dark) Color(0xff232326) else Color.White; val edge = if (dark) Color(0x12ffffff) else Color(0x0f000000); val field = if (dark) Color(0x17ffffff) else Color(0x0d000000); val bar = if (dark) Color(0xff1b1b1e) else Color(0xfffafafb)
}
val LocalTones = staticCompositionLocalOf { Tones(true) }
val tones @Composable get() = LocalTones.current
@OptIn(ExperimentalTextApi::class) private fun inter(w: Int) = Font(R.font.inter, FontWeight(w), variationSettings = FontVariation.Settings(FontVariation.weight(w)))
val INTER = FontFamily(inter(400), inter(500), inter(600), inter(700))

@Composable fun Txt(s: String, size: Float = 15f, weight: Int = 400, color: Color = tones.text, align: TextAlign = TextAlign.Start, lines: Int = Int.MAX_VALUE, m: Modifier = Modifier) =
    BasicText(s, m, TextStyle(color = color, fontSize = size.sp, fontFamily = INTER, fontWeight = FontWeight(weight), textAlign = align, letterSpacing = if (size >= 20f) (-.018f).em else 0.em, lineHeight = (size * if (size >= 20f) 1.24f else 1.4f).sp), maxLines = lines, overflow = TextOverflow.Ellipsis)

// ---- symbols, the same as on the computer
private var paths: Map<String, String> = emptyMap(); private val made = HashMap<String, Path>()
@Composable fun Sym(name: String, size: Dp = 22.dp, color: Color = tones.text, m: Modifier = Modifier) { val c = LocalContext.current
    val p = remember(name) { if (paths.isEmpty()) paths = c.assets.open("symbols.txt").bufferedReader().readLines().associate { it.substringBefore('\t') to it.substringAfter('\t') }; made.getOrPut(name) { paths[name]?.let { PathParser().parsePathString(it).toPath() } ?: Path() } }
    Canvas(m.size(size)) { scale(this.size.width / 256f, Offset.Zero) { drawPath(p, color) } } }

/** Everything that can be pressed gives way, leans to where the finger goes, and springs back. */
fun Modifier.press(on: Boolean = true, deep: Float = .94f, what: String? = null, act: () -> Unit): Modifier = composed {
    val go = rememberCoroutineScope(); val z = remember { Animatable(1f) }; val x = remember { Animatable(0f) }; val y = remember { Animatable(0f) }; val now by rememberUpdatedState(act); val buzz = LocalHapticFeedback.current
    val bounce = spring<Float>(dampingRatio = .42f, stiffness = 420f)
    this.graphicsLayer { scaleX = z.value + kotlin.math.abs(x.value) * .0022f; scaleY = z.value + kotlin.math.abs(y.value) * .0022f; translationX = x.value; translationY = y.value; rotationZ = x.value * .06f }
        .semantics(mergeDescendants = true) { role = Role.Button; if (what != null) contentDescription = what; if (!on) disabled(); onClick { if (on) now(); on } }
        .then(if (!on) Modifier else Modifier.pointerInput(Unit) { awaitEachGesture { val d = awaitFirstDown(); go.launch { z.animateTo(deep, spring(.6f, 900f)) }; var hit = true
            while (true) { val e = awaitPointerEvent(); val p = e.changes.firstOrNull { it.id == d.id } ?: run { hit = false; null } ?: break; val far = p.position - Offset(size.width / 2f, size.height / 2f); val room = 36.dp.toPx()
                if (p.position.x < -room || p.position.y < -room || p.position.x > size.width + room || p.position.y > size.height + room) hit = false else hit = true
                if (p.isConsumed) { hit = false; break }; if (!p.pressed) break; val move = p.position - d.position; go.launch { x.snapTo((far.x / size.width).coerceIn(-1f, 1f) * move.getDistance().coerceAtMost(60f) * .22f) }; go.launch { y.snapTo((far.y / size.height).coerceIn(-1f, 1f) * move.getDistance().coerceAtMost(60f) * .22f) } }
            go.launch { z.animateTo(1f, bounce) }; go.launch { x.animateTo(0f, bounce) }; go.launch { y.animateTo(0f, bounce) }; if (hit) { buzz.performHapticFeedback(HapticFeedbackType.TextHandleMove); now() } } })
}

@Composable fun Card(m: Modifier = Modifier, pad: Dp = 16.dp, inside: @Composable ColumnScope.() -> Unit) { val t = tones; Column(m.fillMaxWidth().clip(RoundedCornerShape(16.dp)).background(t.card).border(1.dp, t.edge, RoundedCornerShape(16.dp)).padding(pad), content = inside) }
/** The line between two rows of a list; it begins where their words begin. */
@Composable fun Rule(from: Dp = 60.dp) = Box(Modifier.fillMaxWidth().padding(start = from).height(1.dp).background(tones.edge))
@Composable fun Btn(s: String, sym: String? = null, main: Boolean = true, on: Boolean = true, m: Modifier = Modifier, act: () -> Unit) { val t = tones; val c = if (main) Color.White else t.text
    Row(m.press(on, deep = .96f, act = act).alpha_(if (on) 1f else .45f).clip(RoundedCornerShape(13.dp)).background(if (main) PINK else t.field).heightIn(min = 46.dp).padding(horizontal = 20.dp, vertical = 10.dp), Arrangement.spacedBy(8.dp, Alignment.CenterHorizontally), Alignment.CenterVertically) { if (sym != null) Sym(sym, 19.dp, c); Txt(s, 15f, 600, c, lines = 1) } }
private fun Modifier.alpha_(a: Float) = graphicsLayer { alpha = a }
/** A sign on a small square of its colour, as in the Settings of the computer. */
@Composable fun Tile(sym: String, color: Color, size: Dp = 34.dp) = Box(Modifier.size(size).clip(RoundedCornerShape(size * .27f)).background(color), Alignment.Center) { Sym(sym, size * .58f, Color.White) }
@Composable fun Round(sym: String, what: String, size: Dp = 44.dp, back: Color = tones.field, color: Color = tones.text, act: () -> Unit) = Box(Modifier.press(what = what, deep = .88f, act = act).size(size).clip(CircleShape).background(back), Alignment.Center) { Sym(sym, size * .44f, color) }
@Composable fun Toggle(on: Boolean, what: String, set: (Boolean) -> Unit) { val x by animateFloatAsState(if (on) 1f else 0f, spring(.62f, 520f), label = "x"); val off = tones.text.copy(alpha = .17f); val c by animateColorAsState(if (on) PINK else off, label = "c")
    Box(Modifier.semantics { toggleableState = if (on) androidx.compose.ui.state.ToggleableState.On else androidx.compose.ui.state.ToggleableState.Off }.press(what = what, deep = .92f) { set(!on) }.size(48.dp, 29.dp).clip(CircleShape).drawBehind { drawRect(c) }) { Box(Modifier.offset(x = (2.5f + 19 * x).dp, y = 2.5.dp).size(24.dp).clip(CircleShape).background(Color.White)) } }
@Composable fun Field(v: String, hint: String, secret: Boolean = false, kind: KeyboardType = KeyboardType.Text, last: Boolean = false, m: Modifier = Modifier, lines: Int = 1, done: () -> Unit = {}, set: (String) -> Unit) { val t = tones; var see by remember { mutableStateOf(false) }
    Row(m.fillMaxWidth().clip(RoundedCornerShape(12.dp)).background(t.field).border(1.dp, t.edge, RoundedCornerShape(12.dp)).padding(horizontal = 16.dp), verticalAlignment = Alignment.CenterVertically) {
        BasicTextField(v, set, Modifier.weight(1f).padding(vertical = 14.dp).semantics { contentDescription = hint }, textStyle = TextStyle(color = t.text, fontSize = 16.sp, fontFamily = INTER), singleLine = lines == 1, minLines = lines, cursorBrush = SolidColor(PINK), keyboardOptions = KeyboardOptions(keyboardType = if (secret) KeyboardType.Password else kind, imeAction = if (lines > 1) ImeAction.Default else if (last) ImeAction.Done else ImeAction.Next, autoCorrectEnabled = !secret && kind == KeyboardType.Text), keyboardActions = KeyboardActions(onDone = { done() }), visualTransformation = if (secret && !see) PasswordVisualTransformation() else VisualTransformation.None, decorationBox = { f -> Box { if (v.isEmpty()) Txt(hint, 16f, color = t.dim); f() } })
        if (secret) Box(Modifier.press(what = if (see) t("Hide the password") else t("Show the password")) { see = !see }.padding(8.dp)) { Sym(if (see) "eye-slash" else "eye", 22.dp, t.dim) } } }
