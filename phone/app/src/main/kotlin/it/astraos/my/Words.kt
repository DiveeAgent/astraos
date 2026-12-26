package it.astraos.my

import android.content.Context
import java.util.Locale

/** English in the code; lang/<code>.txt has "English = other", one a line. */
private var words: Map<String, String> = emptyMap()
fun speak(c: Context, code: String = Locale.getDefault().language) {
    words = runCatching { c.assets.open("lang/$code.txt").bufferedReader().readLines().mapNotNull { l -> l.split(" = ", limit = 2).takeIf { it.size == 2 && !l.startsWith("#") }?.let { it[0].replace("\\n", "\n") to it[1].replace("\\n", "\n") } }.toMap() }.getOrDefault(emptyMap())
}
fun t(s: String, vararg a: Any): String { var o = words[s] ?: s; for (x in a) { val i = o.indexOf("{}"); if (i < 0) break; o = o.substring(0, i) + x + o.substring(i + 2) }; return o }
fun bytes(n: Long): String { if (n < 1000) return "$n B"; var v = n / 1000.0; for (u in listOf("KB", "MB", "GB")) { if (v < 1000 || u == "GB") return (if (v < 10) "%.1f" else "%.0f").format(v) + " " + u; v /= 1000 }; return "" }
