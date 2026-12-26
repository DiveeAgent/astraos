package it.astraos.my

import org.json.JSONObject

// The MyAstra that people load from the site neither hears the notifications nor
// touches the screen. These two are never there; so the rest need not know.
class Ears private constructor() {
    companion object { val here: Ears? = null; fun may() = false; fun wake() {} }
    fun all(): List<JSONObject> = emptyList()
    fun dismiss(k: String) {}
    fun act(k: String, i: Int, text: String) {}
}
class Touch private constructor() {
    companion object { val here: Touch? = null }
    fun touch(v: JSONObject) {}
    fun key(k: String) {}
    fun type(s: String) {}
}
