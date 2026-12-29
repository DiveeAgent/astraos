package it.astraos.mechat

/** phone/engine/src/lib.rs: the same engine as on the computer. */
object Engine {
    init { System.loadLibrary("mechat") }
    @JvmStatic external fun begin(dir: String, base: String, lang: String, name: String)
    /** {ok, with}. It may take as long as the server does. */
    @JvmStatic external fun act(what: String, with: String): String
    /** Waits until something happens. */
    @JvmStatic external fun next(): String
}
