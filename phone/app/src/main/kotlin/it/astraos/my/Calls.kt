package it.astraos.my

import android.Manifest
import android.annotation.SuppressLint
import android.content.*
import android.media.AudioManager
import android.net.Uri
import android.provider.CallLog
import android.provider.ContactsContract
import android.telecom.TelecomManager
import android.telephony.TelephonyManager
import org.json.JSONObject

/** Who is calling, and answering from the computer. */
object Calls {
    /** (the list of calls, and with it the number of who calls, is not for apps of the Play Store) */
    val NEEDS = listOfNotNull(Manifest.permission.READ_PHONE_STATE, if (BuildConfig.PLAY) null else Manifest.permission.READ_CALL_LOG, Manifest.permission.ANSWER_PHONE_CALLS, Manifest.permission.CALL_PHONE).toTypedArray()
    fun may() = may(Manifest.permission.READ_PHONE_STATE, Manifest.permission.ANSWER_PHONE_CALLS)
    private var number = ""; private var state = "idle"; private var since = 0L; private var out = false
    // (it comes twice: without the number, and with it)
    private val ear = object : BroadcastReceiver() { @Suppress("DEPRECATION") override fun onReceive(c: Context, i: Intent) { i.getStringExtra(TelephonyManager.EXTRA_INCOMING_NUMBER)?.let { if (it.isNotEmpty()) number = it }; set(when (i.getStringExtra(TelephonyManager.EXTRA_STATE)) { TelephonyManager.EXTRA_STATE_RINGING -> "ring"; TelephonyManager.EXTRA_STATE_OFFHOOK -> "active"; else -> "idle" }) } }
    private var on = false
    fun start() { if (on || !may(Manifest.permission.READ_PHONE_STATE)) return; on = true; androidx.core.content.ContextCompat.registerReceiver(Hub.app, ear, IntentFilter(TelephonyManager.ACTION_PHONE_STATE_CHANGED), androidx.core.content.ContextCompat.RECEIVER_EXPORTED) }
    fun stop() { if (on) runCatching { Hub.app.unregisterReceiver(ear) }; on = false }
    private fun set(s: String) { if (s == "active" && state != "active") { out = state == "idle"; since = System.currentTimeMillis() }; if (s == "ring") out = false; state = s; if (Hub.flag("calls")) Hub.work.execute { val v = now(); Phone.all("call") { JSONObject(v.toString()) }; if (s == "idle") { number = ""; since = 0 } } }
    fun now(): JSONObject { val v = JSONObject().put("state", state).put("out", out).put("number", number).put("since", since); if (number.isNotEmpty() && Contacts.may()) runCatching {
        Hub.app.contentResolver.query(Uri.withAppendedPath(ContactsContract.PhoneLookup.CONTENT_FILTER_URI, Uri.encode(number)), arrayOf(ContactsContract.PhoneLookup.DISPLAY_NAME, ContactsContract.PhoneLookup.PHOTO_THUMBNAIL_URI), null, null, null)?.use { if (it.moveToFirst()) { v.put("name", it.getString(0) ?: ""); it.getString(1)?.let { p -> Hub.app.contentResolver.openInputStream(Uri.parse(p))?.use { s -> v.put("face", android.util.Base64.encodeToString(s.readBytes(), android.util.Base64.NO_WRAP)) } } } } }; return v }
    @SuppressLint("MissingPermission") @Suppress("DEPRECATION") fun answer() { if (may(Manifest.permission.ANSWER_PHONE_CALLS)) Hub.app.getSystemService(TelecomManager::class.java).acceptRingingCall() }
    @SuppressLint("MissingPermission") @Suppress("DEPRECATION") fun end() { if (may(Manifest.permission.ANSWER_PHONE_CALLS) && android.os.Build.VERSION.SDK_INT >= 28) Hub.app.getSystemService(TelecomManager::class.java).endCall() }
    fun mute(on: Boolean) { @Suppress("DEPRECATION") run { Hub.app.getSystemService(AudioManager::class.java).isMicrophoneMute = on } }
    /** Who called and who was called, the newest first. */
    fun recent(most: Int): org.json.JSONArray { val l = org.json.JSONArray(); Hub.app.contentResolver.query(CallLog.Calls.CONTENT_URI, arrayOf(CallLog.Calls.NUMBER, CallLog.Calls.CACHED_NAME, CallLog.Calls.DATE, CallLog.Calls.DURATION, CallLog.Calls.TYPE), null, null, CallLog.Calls.DATE + " DESC")?.use { while (it.moveToNext() && l.length() < most.coerceIn(1, 300)) {
        l.put(JSONObject().put("number", it.getString(0) ?: "").put("name", it.getString(1) ?: "").put("at", it.getLong(2)).put("secs", it.getLong(3)).put("how", when (it.getInt(4)) { CallLog.Calls.OUTGOING_TYPE -> "out"; CallLog.Calls.MISSED_TYPE -> "missed"; CallLog.Calls.REJECTED_TYPE, CallLog.Calls.BLOCKED_TYPE -> "no"; else -> "in" })) } }; return l }
    @SuppressLint("MissingPermission") fun dial(n: String): Boolean { if (!may(Manifest.permission.CALL_PHONE) || n.isBlank()) return false; Hub.app.getSystemService(TelecomManager::class.java).placeCall(Uri.fromParts("tel", n, null), null); return true }
}
