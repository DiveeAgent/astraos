package it.astraos.my

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.input.pointer.PointerInputScope
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.input.pointer.positionChange
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.text.TextRange
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.TextFieldValue
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import org.json.JSONArray
import org.json.JSONObject

/** The phone as the mouse and the keyboard of a computer. The person at the computer has to allow it there. */
object Hand {
    enum class Is { OFF, ASKS, ON }
    var now by mutableStateOf(Is.OFF); private set
    /** Why it is not on (any more). */
    var why by mutableStateOf(""); private set
    @Volatile private var to = ""; @Volatile private var stream: Phone.Stream? = null; @Volatile private var turn = 0; private val gate = Object(); private var waits = JSONArray()

    fun begin(pc: String) { end(); val n = ++turn; to = pc; why = ""; now = Is.ASKS; Hub.work.execute { Phone.say(pc, "hand", JSONObject().put("on", true)); Thread.sleep(65_000); if (turn == n && stream == null) Hub.ui { if (turn == n && now == Is.ASKS) { why = t("There is no answer. The computer needs astraOS 27.1.1 or later."); now = Is.OFF } } } }
    fun end() { if (now == Is.OFF) return; val pc = to; turn++; now = Is.OFF; stream?.stop(); stream = null; Hub.work.execute { Phone.say(pc, "hand", JSONObject().put("on", false)) }; synchronized(gate) { waits = JSONArray(); gate.notifyAll() } }
    /** The computer does not want it (any more). */
    fun heard(from: String, v: JSONObject) { if (from != to || v.optBoolean("on")) return; Hub.ui { if (now != Is.OFF) { turn++; now = Is.OFF; why = when (v.optString("why")) { "locked" -> t("The computer is locked. Unlock it first."); "no" -> t("It was not allowed on the computer."); else -> t("It was stopped on the computer.") } }; stream?.stop(); stream = null } }
    /** It was allowed: what is done here goes there, as fast as it can. */
    fun open(from: String, v: JSONObject): Boolean { if (from != to || now != Is.ASKS) return false; val n = turn; synchronized(gate) { waits = JSONArray() }
        stream = Phone.give(from, v, "hand", 0, JSONObject(), true) { put -> Hub.ui { if (turn == n) now = Is.ON }
            try { while (turn == n) { val l = synchronized(gate) { if (waits.length() == 0) gate.wait(4000); waits.also { waits = JSONArray() } }; if (turn != n) break; val b = l.toString().toByteArray(); put(6, b, b.size) } }
            finally { Hub.ui { if (turn == n) { turn++; now = Is.OFF; stream = null; if (why.isEmpty()) why = t("The connection to the computer was lost.") } } } }; return true }
    /** What is done here. Ways that follow each other are one. */
    fun did(what: String, vararg a: Any) { if (now != Is.ON) return; synchronized(gate) { val last = waits.optJSONArray(waits.length() - 1)
        if (last != null && last.optString(0) == what && (what == "m" || what == "w")) { last.put(1, last.optDouble(1) + (a[0] as Float)); last.put(2, last.optDouble(2) + (a[1] as Float)) } else if (last != null && what == "t" && last.optString(0) == "t") last.put(1, last.optString(1) + a[0])
        else if (waits.length() < 300) waits.put(JSONArray().put(what).also { q -> a.forEach { q.put(if (it is Float) it.toDouble() else it) } }); gate.notifyAll() } }
    fun click(b: Int) { did("b", b, true); did("b", b, false) }
    fun key(k: String, with: String = "") = did("k", k, with)
}

/** One finger moves, a tap clicks; two move the page, or are the right button; a tap and then a stroke drags. */
private suspend fun PointerInputScope.pad() { var tapped = 0L
    awaitEachGesture { val first = awaitFirstDown(); first.consume(); val from = first.uptimeMillis; val again = from - tapped < 260; tapped = 0L; var most = 1; var way = 0f; var rolls = false; var drags = false; var last = from
        while (true) { val e = awaitPointerEvent(); val l = e.changes.filter { it.pressed }; last = e.changes.maxOf { it.uptimeMillis }; if (l.isEmpty()) { e.changes.forEach { it.consume() }; break }; most = maxOf(most, l.size)
            val dx = l.map { it.positionChange().x }.average().toFloat() / density; val dy = l.map { it.positionChange().y }.average().toFloat() / density; way += kotlin.math.hypot(dx, dy); l.forEach { it.consume() }; if (way < 3f || dx == 0f && dy == 0f) continue
            if (l.size >= 2 && !drags) { rolls = true; Hand.did("w", dx, dy) } else if (!rolls) { if (again && !drags && way > 5f) { drags = true; Hand.did("b", 0, true) }; Hand.did("m", dx, dy) } }
        if (rolls) Hand.did("W"); if (drags) Hand.did("b", 0, false) else if (!rolls && way < 9f && last - from < 280) { Hand.click(when (most) { 1 -> 0; 2 -> 1; else -> 2 }); if (most == 1) tapped = last } } }

private const val MARK = "\u200b"
/** What is written goes over as it is written; what the keyboard of the phone puts right is put right there too. */
@Composable private fun Writer(m: Modifier) { val c = tones; var v by remember { mutableStateOf(TextFieldValue(MARK, TextRange(1))) }
    Box(m.clip(RoundedCornerShape(14.dp)).background(c.field).padding(horizontal = 14.dp, vertical = 13.dp)) { if (v.text.length <= 1) Txt(t("Write on the computer"), 15f, color = c.dim)
        BasicTextField(v, { n -> val a = v.text; val b = n.text; var i = 0; while (i < a.length && i < b.length && a[i] == b[i]) i++; val gone = a.substring(i).let { s -> s.codePointCount(0, s.length) }; repeat(minOf(gone, 200)) { Hand.key("backspace") }; val more = b.substring(i).replace(MARK, "")
            for ((j, s) in more.split("\n").withIndex()) { if (j > 0) Hand.key("enter"); if (s.isNotEmpty()) Hand.did("t", s) }; v = if (!b.startsWith(MARK) || b.length > 400) TextFieldValue(MARK, TextRange(1)) else n },
            Modifier.fillMaxWidth(), textStyle = TextStyle(color = c.text, fontSize = 15.sp), cursorBrush = SolidColor(PINK), singleLine = true, keyboardOptions = KeyboardOptions(imeAction = ImeAction.Send), keyboardActions = KeyboardActions(onAny = { Hand.key("enter"); v = TextFieldValue(MARK, TextRange(1)) })) } }

@Composable fun HandPage(leave: () -> Unit) { val pcs = Hub.own.filter { it.kind == "computer" }; var pc by remember { mutableStateOf(pcs.singleOrNull()) }; val view = LocalView.current; BackHandler { leave() }
    DisposableEffect(Unit) { view.keepScreenOn = true; onDispose { view.keepScreenOn = false; Hand.end() } }; LaunchedEffect(pc) { pc?.let { Hand.begin(it.id) } }
    Column(Modifier.fillMaxSize().systemBarsPadding().imePadding().padding(14.dp), Arrangement.spacedBy(12.dp)) {
        Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(12.dp), Alignment.CenterVertically) { Round("x", t("Close"), 42.dp) { leave() }; Txt(pc?.name ?: t("Control the computer"), 18f, 600, lines = 1, m = Modifier.weight(1f)); if (Hand.now == Hand.Is.ON) Round("arrows-out-simple", t("Full screen"), 42.dp) { Hand.key("f11") } }
        if (Hand.now != Hand.Is.ON) Column(Modifier.fillMaxSize(), Arrangement.spacedBy(12.dp, Alignment.CenterVertically), Alignment.CenterHorizontally) { val p = pc
            Tile("cursor-click.fill", PINK, 64.dp); Spacer(Modifier.height(2.dp))
            if (p == null) { Txt(t("Which computer?"), 21f, 700, align = TextAlign.Center); for (q in pcs) Btn(q.name, "laptop.fill", main = false) { pc = q }; if (pcs.isEmpty()) Txt(t("Turn on your astraOS computer and sign in with the same astraID."), 14.5f, color = tones.dim, align = TextAlign.Center) }
            else if (Hand.now == Hand.Is.ASKS) { Txt(t("Allow it on the computer"), 21f, 700, align = TextAlign.Center); Txt(t("{} asks whether this phone may move the pointer and write there.", p.name), 14.5f, color = tones.dim, align = TextAlign.Center); Spacer(Modifier.height(4.dp)); Btn(t("Cancel"), main = false) { leave() } }
            else { Txt(t("Not connected"), 21f, 700, align = TextAlign.Center); Txt(Hand.why, 14.5f, color = tones.dim, align = TextAlign.Center); Spacer(Modifier.height(4.dp)); Btn(t("Try again")) { Hand.begin(p.id) } } }
        else {
            Box(Modifier.fillMaxWidth().weight(1f).clip(RoundedCornerShape(26.dp)).background(tones.card).pointerInput(Unit) { pad() }, Alignment.Center) { Column(Modifier.padding(26.dp), Arrangement.spacedBy(8.dp), Alignment.CenterHorizontally) { Sym("hand-pointing", 34.dp, tones.dim); Txt(t("Tap to click, with two fingers for the right button. Two fingers scroll. Tap and then drag to move things."), 13.5f, color = tones.dim, align = TextAlign.Center) } }
            Writer(Modifier.fillMaxWidth())
            Row(Modifier.fillMaxWidth(), Arrangement.SpaceBetween) { for ((s, n, k) in listOf(Triple("x-circle", "Escape", "escape"), Triple("caret-left", "Left", "left"), Triple("caret-up", "Up", "up"), Triple("caret-down", "Down", "down"), Triple("caret-right", "Right", "right"), Triple("backspace", "Delete", "backspace"), Triple("arrow-elbow-down-left", "Enter", "enter"))) Round(s, t(n), 43.dp) { Hand.key(k) } }
            Row(Modifier.fillMaxWidth(), Arrangement.SpaceBetween) { for ((s, n, k) in listOf(Triple("command", "Apps", "super"), Triple("skip-back.fill", "Previous", "prev"), Triple("play-pause.fill", "Play or pause", "play"), Triple("skip-forward.fill", "Next", "next"), Triple("speaker-x", "Mute", "mute"), Triple("speaker-low", "Quieter", "quieter"), Triple("speaker-high", "Louder", "louder"))) Round(s, t(n), 43.dp) { Hand.key(k) } }
        }
    } }
/** (written out, so that words.py finds them) */
@Suppress("unused") private fun names() = listOf(t("Escape"), t("Left"), t("Up"), t("Down"), t("Right"), t("Delete"), t("Enter"), t("Apps"), t("Previous"), t("Play or pause"), t("Next"), t("Mute"), t("Quieter"), t("Louder"))
