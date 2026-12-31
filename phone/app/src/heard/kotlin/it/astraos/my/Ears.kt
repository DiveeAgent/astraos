package it.astraos.my

import android.app.Notification
import android.app.RemoteInput
import android.content.ComponentName
import android.content.Intent
import android.graphics.Bitmap
import android.graphics.drawable.BitmapDrawable
import android.os.Bundle
import android.provider.Settings
import android.service.notification.NotificationListenerService
import android.service.notification.StatusBarNotification
import org.json.JSONArray
import org.json.JSONObject

/** The notifications of the phone, for the computer. */
class Ears : NotificationListenerService() {
    companion object { @Volatile var here: Ears? = null
        fun may() = Settings.Secure.getString(Hub.app.contentResolver, "enabled_notification_listeners")?.contains(Hub.app.packageName) == true
        fun wake() { if (may() && here == null) runCatching { requestRebind(ComponentName(Hub.app, Ears::class.java)) } }
    }
    private val told = HashMap<String, String>()
    override fun onListenerConnected() { here = this; Phone.hi(true); if (Phone.there && on()) Phone.all("notes") { JSONObject().put("all", JSONArray(all())) } }
    override fun onListenerDisconnected() { here = null; Phone.hi(true) }
    private fun on() = Hub.flag("notes")
    fun all(): List<JSONObject> = if (!on()) emptyList() else runCatching { activeNotifications.orEmpty().toList() }.getOrDefault(emptyList()).mapNotNull(::read)
    override fun onNotificationPosted(n: StatusBarNotification) { if (!on()) return; val v = read(n) ?: return; synchronized(told) { val s = v.toString(); if (told[n.key] == s) return; told[n.key] = s; if (told.size > 200) told.clear() }; if (Phone.there) Phone.all("note") { JSONObject(v.toString()) } }
    override fun onNotificationRemoved(n: StatusBarNotification) { synchronized(told) { told.remove(n.key) }; if (on() && Phone.there) Phone.all("unnote") { JSONObject().put("key", n.key) } }

    /** Not ours, not the heading of a group, not what only says that something runs. */
    private fun read(s: StatusBarNotification): JSONObject? { val n = s.notification; if (s.packageName == packageName || n.flags and Notification.FLAG_GROUP_SUMMARY != 0) return null; val call = n.category == Notification.CATEGORY_CALL; if (n.flags and (Notification.FLAG_ONGOING_EVENT or Notification.FLAG_FOREGROUND_SERVICE) != 0 && !call) return null
        val e = n.extras; val get = { k: String -> e.getCharSequence(k)?.toString()?.trim() ?: "" }; val title = get(Notification.EXTRA_TITLE); val text = get(Notification.EXTRA_BIG_TEXT).ifEmpty { get(Notification.EXTRA_TEXT) }.ifEmpty { e.getCharSequenceArray(Notification.EXTRA_TEXT_LINES)?.joinToString("\n") ?: "" }; if (title.isEmpty() && text.isEmpty()) return null
        val rank = Ranking(); val silent = currentRanking?.getRanking(s.key, rank) == true && rank.importance < android.app.NotificationManager.IMPORTANCE_DEFAULT; val app = runCatching { packageManager.getApplicationLabel(packageManager.getApplicationInfo(s.packageName, 0)).toString() }.getOrDefault(s.packageName)
        val acts = JSONArray(); n.actions?.take(4)?.forEach { acts.put(JSONObject().put("title", it.title?.toString() ?: "").put("reply", it.remoteInputs?.any { r -> r.allowFreeFormInput } == true)) }
        return JSONObject().put("key", s.key).put("pkg", s.packageName).put("app", app).put("title", title.take(300)).put("text", text.take(4000)).put("sub", get(Notification.EXTRA_SUB_TEXT).ifEmpty { get(Notification.EXTRA_CONVERSATION_TITLE) }.take(200)).put("time", s.postTime).put("silent", silent).put("clear", s.isClearable).put("call", call).put("acts", acts).apply { face(n)?.let { put("pic", it) } } }
    /** Who it is from: the picture beside the text. */
    private fun face(n: Notification): String? = runCatching { val d = n.getLargeIcon()?.loadDrawable(this) as? BitmapDrawable ?: return null; Phone.jpg(Bitmap.createScaledBitmap(d.bitmap, 112, 112, true), 78) }.getOrNull()

    fun dismiss(k: String) = runCatching { cancelNotification(k) }
    fun act(k: String, i: Int, text: String) { val a = activeNotifications.firstOrNull { it.key == k }?.notification?.actions?.getOrNull(i) ?: return; val r = a.remoteInputs
        if (r != null && r.isNotEmpty() && text.isNotEmpty()) { val go = Intent().addFlags(Intent.FLAG_RECEIVER_FOREGROUND); RemoteInput.addResultsToIntent(r, go, Bundle().apply { r.forEach { putCharSequence(it.resultKey, text) } }); a.actionIntent.send(this, 0, go) } else a.actionIntent.send() }
}
