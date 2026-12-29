package it.astraos.mechat

import android.content.Context
import android.text.format.DateFormat
import java.text.SimpleDateFormat
import java.util.*

/** English in the code; assets/lang/<code>.txt has "English = other", one a line. */
private var words: Map<String, String> = emptyMap()
fun speak(c: Context, code: String = Locale.getDefault().language) {
    words = runCatching { c.assets.open("lang/$code.txt").bufferedReader().readLines().mapNotNull { l -> l.split(" = ", limit = 2).takeIf { it.size == 2 && !l.startsWith("#") }?.let { it[0].replace("\\n", "\n") to it[1].replace("\\n", "\n") } }.toMap() }.getOrDefault(emptyMap())
}
fun t(s: String, vararg a: Any): String { var o = words[s] ?: s; for (x in a) { val i = o.indexOf("{}"); if (i < 0) break; o = o.substring(0, i) + x + o.substring(i + 2) }; return o }
fun bytes(n: Long): String { if (n < 1000) return "$n B"; var v = n / 1000.0; for (u in listOf("KB", "MB", "GB")) { if (v < 1000 || u == "GB") return (if (v < 10) "%.1f" else "%.0f").format(v) + " " + u; v /= 1000 }; return "" }

// ---- when something was: seconds, as the engine counts them
fun now() = System.currentTimeMillis() / 1000
private fun cal(s: Long) = Calendar.getInstance().apply { timeInMillis = s * 1000 }
fun same(a: Long, b: Long): Boolean { val x = cal(a); val y = cal(b); return x[Calendar.YEAR] == y[Calendar.YEAR] && x[Calendar.DAY_OF_YEAR] == y[Calendar.DAY_OF_YEAR] }
private fun form(s: Long, f: String) = SimpleDateFormat(f, Locale.getDefault()).format(Date(s * 1000))
private fun best(s: Long, f: String) = form(s, DateFormat.getBestDateTimePattern(Locale.getDefault(), f))
private fun String.cap() = replaceFirstChar { it.uppercase() }
fun clock(s: Long): String = DateFormat.getTimeFormat(Hub.app).format(Date(s * 1000))
fun dayText(s: Long): String { val n = now(); return when { same(s, n) -> t("Today"); same(s, n - 86400) -> t("Yesterday"); same(s, n + 86400) -> t("Tomorrow"); kotlin.math.abs(n - s) < 6 * 86400 -> form(s, "EEEE").cap(); cal(s)[Calendar.YEAR] == cal(n)[Calendar.YEAR] -> best(s, "EEEdMMMM").cap(); else -> best(s, "dMMMMyyyy") } }
fun shortTime(s: Long): String { if (s < 1) return ""; val n = now(); return when { same(s, n) -> clock(s); same(s, n - 86400) -> t("Yesterday"); n - s < 6 * 86400 -> form(s, "EEE").cap(); else -> DateFormat.getDateFormat(Hub.app).format(Date(s * 1000)) } }
fun fullTime(s: Long) = dayText(s) + ", " + clock(s)
fun longDay(s: Long, all: Boolean) = best(s, "EEEEdMMMM").cap() + if (all) "" else ", " + clock(s)
fun monthShort(s: Long) = form(s, "MMM").take(3).uppercase(); fun dayOf(s: Long) = cal(s)[Calendar.DAY_OF_MONTH].toString()
fun secsText(s: Double): String { val n = s.toLong().coerceAtLeast(0); return "%d:%02d".format(n / 60, n % 60) }
