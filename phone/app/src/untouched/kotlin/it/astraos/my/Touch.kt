package it.astraos.my

import org.json.JSONObject

// Only the full MyAstra touches the screen. In the others this is never there; so the
// rest need not know.
class Touch private constructor() {
    companion object { val here: Touch? = null }
    fun touch(v: JSONObject) {}
    fun key(k: String) {}
    fun type(s: String) {}
}
