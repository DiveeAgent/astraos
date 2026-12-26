package it.astraos.my

import android.accessibilityservice.AccessibilityService
import android.accessibilityservice.GestureDescription
import android.graphics.Path
import android.os.Build
import android.os.Bundle
import android.view.accessibility.AccessibilityEvent
import android.view.accessibility.AccessibilityNodeInfo
import org.json.JSONObject

/** The mouse and the keys of the computer, on this screen. It reads nothing of what is shown. */
class Touch : AccessibilityService() {
    companion object { @Volatile var here: Touch? = null }
    override fun onServiceConnected() { here = this; Phone.hi(true) }
    override fun onUnbind(i: android.content.Intent?): Boolean { here = null; Phone.hi(true); return super.onUnbind(i) }
    override fun onAccessibilityEvent(e: AccessibilityEvent?) {}
    override fun onInterrupt() {}
    /** x and y from 0 to 1. */
    fun touch(v: JSONObject) { val s = Screen.size(this); val at = { a: String, n: Int -> (v.optDouble(a, 0.0).coerceIn(0.0, 1.0) * (n - 1)).toFloat() }; val p = Path().apply { moveTo(at("x", s.x), at("y", s.y)) }
        val ms = when (v.optString("k")) { "hold" -> 650L; "swipe" -> { p.lineTo(at("x2", s.x), at("y2", s.y)); v.optLong("ms", 200).coerceIn(30, 3000) } else -> 40L }; dispatchGesture(GestureDescription.Builder().addStroke(GestureDescription.StrokeDescription(p, 0, ms)).build(), null, null) }
    fun key(k: String) { when (k) { "back" -> performGlobalAction(GLOBAL_ACTION_BACK); "home" -> performGlobalAction(GLOBAL_ACTION_HOME); "recents" -> performGlobalAction(GLOBAL_ACTION_RECENTS); "notes" -> performGlobalAction(GLOBAL_ACTION_NOTIFICATIONS); "lock" -> if (Build.VERSION.SDK_INT >= 28) performGlobalAction(GLOBAL_ACTION_LOCK_SCREEN)
        "enter" -> field()?.let { if (Build.VERSION.SDK_INT >= 30 && it.performAction(AccessibilityNodeInfo.AccessibilityAction.ACTION_IME_ENTER.id)) return; put(it, "\n", 0) }; "del" -> field()?.let { put(it, "", 1) } } }
    fun type(s: String) { field()?.let { put(it, s, 0) } }
    private fun field() = findFocus(AccessibilityNodeInfo.FOCUS_INPUT)?.takeIf { it.isEditable }
    private fun put(n: AccessibilityNodeInfo, s: String, away: Int) { n.refresh(); val old = if (Build.VERSION.SDK_INT >= 26 && n.isShowingHintText) "" else n.text?.toString() ?: ""; var a = n.textSelectionStart.takeIf { it in 0..old.length } ?: old.length; val b = n.textSelectionEnd.takeIf { it in 0..old.length } ?: a; val (lo, hi) = minOf(a, b) to maxOf(a, b); a = if (lo == hi) maxOf(0, lo - away) else lo
        n.performAction(AccessibilityNodeInfo.ACTION_SET_TEXT, Bundle().apply { putCharSequence(AccessibilityNodeInfo.ACTION_ARGUMENT_SET_TEXT_CHARSEQUENCE, old.substring(0, a) + s + old.substring(hi)) }); val at = a + s.length; n.performAction(AccessibilityNodeInfo.ACTION_SET_SELECTION, Bundle().apply { putInt(AccessibilityNodeInfo.ACTION_ARGUMENT_SELECTION_START_INT, at); putInt(AccessibilityNodeInfo.ACTION_ARGUMENT_SELECTION_END_INT, at) }) }
}
