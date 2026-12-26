package it.astraos.my

import android.util.Base64
import org.json.JSONObject
import java.math.BigInteger
import java.nio.ByteBuffer
import java.security.*
import java.security.interfaces.ECPublicKey
import java.security.spec.*
import javax.crypto.Cipher
import javax.crypto.KeyAgreement
import javax.crypto.Mac
import javax.crypto.spec.GCMParameterSpec
import javax.crypto.spec.SecretKeySpec

/** The keys of a person, as in crates/link/src/keys.rs: what one closes the others open. */
object Keys {
    private val rnd = SecureRandom()
    private const val FLAGS = Base64.URL_SAFE or Base64.NO_PADDING or Base64.NO_WRAP
    fun random(n: Int) = ByteArray(n).also { rnd.nextBytes(it) }
    fun b64(b: ByteArray): String = Base64.encodeToString(b, FLAGS)
    fun unb64(s: String): ByteArray = Base64.decode(s, FLAGS)
    fun hex(b: ByteArray) = b.joinToString("") { "%02x".format(it) }
    fun unhex(s: String) = ByteArray(s.length / 2) { s.substring(it * 2, it * 2 + 2).toInt(16).toByte() }
    fun sha(vararg b: ByteArray): ByteArray = MessageDigest.getInstance("SHA-256").run { b.forEach { update(it) }; digest() }
    private fun mac(k: ByteArray) = Mac.getInstance("HmacSHA256").apply { init(SecretKeySpec(k, "HmacSHA256")) }
    fun hmac(k: ByteArray, m: ByteArray): ByteArray = mac(k).doFinal(m)
    fun hkdf(k: ByteArray, what: String): ByteArray = hmac(hmac(ByteArray(32), k), what.toByteArray() + 1)

    private fun gcm(mode: Int, k: ByteArray, nonce: ByteArray, label: String) = Cipher.getInstance("AES/GCM/NoPadding").apply {
        init(mode, SecretKeySpec(k, "AES"), GCMParameterSpec(128, nonce)); updateAAD(label.toByteArray())
    }
    fun seal(k: ByteArray, nonce: ByteArray, label: String, m: ByteArray, from: Int = 0, n: Int = m.size): ByteArray = gcm(Cipher.ENCRYPT_MODE, k, nonce, label).doFinal(m, from, n)
    fun unseal(k: ByteArray, nonce: ByteArray, label: String, m: ByteArray, from: Int = 0): ByteArray = gcm(Cipher.DECRYPT_MODE, k, nonce, label).doFinal(m, from, m.size - from)
    fun close(k: ByteArray, label: String, m: ByteArray): String { val n = random(12); return b64(n + seal(k, n, label, m)) }
    fun open(k: ByteArray, label: String, s: String): ByteArray { val b = unb64(s); return unseal(k, b.copyOf(12), label, b, 12) }
    /** The nonce of a piece: which file (or kind), which piece. */
    fun spot(f: Int, i: Long): ByteArray = ByteBuffer.allocate(12).putInt(f).putLong(i).array()

    /** From the password: what the server sees, and what it does not. */
    fun fromWord(word: String, salt: ByteArray, rounds: Int): Pair<String, ByteArray> {
        val m = mac(word.toByteArray()); m.update(salt); var u = m.doFinal(byteArrayOf(0, 0, 0, 1)); val o = u.copyOf()
        repeat(rounds.coerceIn(100_000, 10_000_000) - 1) { u = m.doFinal(u); for (i in o.indices) o[i] = (o[i].toInt() xor u[i].toInt()).toByte() }
        return b64(hkdf(o, "astra auth")) to hkdf(o, "astra keys")
    }

    // ---- P-256, for PetalDrop
    private val curve: ECParameterSpec by lazy { AlgorithmParameters.getInstance("EC").apply { init(ECGenParameterSpec("secp256r1")) }.getParameterSpec(ECParameterSpec::class.java) }
    fun pair(): KeyPair = KeyPairGenerator.getInstance("EC").apply { initialize(ECGenParameterSpec("secp256r1")) }.generateKeyPair()
    private fun fixed(n: BigInteger): ByteArray { val b = n.toByteArray(); return if (b.size >= 32) b.copyOfRange(b.size - 32, b.size) else ByteArray(32 - b.size) + b }
    fun raw(p: PublicKey): ByteArray { val w = (p as ECPublicKey).w; return byteArrayOf(4) + fixed(w.affineX) + fixed(w.affineY) }
    private fun public_(b: ByteArray): PublicKey {
        require(b.size == 65 && b[0] == 4.toByte()); val p = ECPoint(BigInteger(1, b.copyOfRange(1, 33)), BigInteger(1, b.copyOfRange(33, 65)))
        return KeyFactory.getInstance("EC").generatePublic(ECPublicKeySpec(p, curve))
    }
    fun private_(b: ByteArray): PrivateKey = KeyFactory.getInstance("EC").generatePrivate(PKCS8EncodedKeySpec(b))
    fun shared(mine: PrivateKey, theirs: ByteArray): ByteArray = KeyAgreement.getInstance("ECDH").run { init(mine); doPhase(public_(theirs), true); generateSecret() }
}

/** Two keys of a device, one of which others may know. */
class Pair2(val secret: PrivateKey, val public_: String) {
    companion object { fun new() = Keys.pair().let { Pair2(it.private, Keys.b64(Keys.raw(it.public))) } }
}

/** Someone who has come in on this device. */
data class Me(val id: String, val name: String, val mail: String, val device: String, val token: String, val key: ByteArray, val pair: Pair2) {
    private val data by lazy { Keys.hkdf(key, "astra data") }
    val phone by lazy { Keys.hkdf(key, "astra phone") }
    /** What shows other devices of the same person that a drop comes from one of them. */
    val petal by lazy { Keys.hkdf(key, "astra petal") }
    fun close(kind: String, id: String, v: JSONObject) = Keys.close(data, "$kind/$id", v.toString().toByteArray())
    fun open(kind: String, id: String, s: String): JSONObject? = runCatching { JSONObject(String(Keys.open(data, "$kind/$id", s))) }.getOrNull()
    fun json(): JSONObject = JSONObject().put("id", id).put("name", name).put("mail", mail).put("device", device).put("token", token).put("key", Keys.b64(key)).put("secret", Keys.b64(pair.secret.encoded)).put("public", pair.public_)
    override fun equals(other: Any?) = other is Me && other.token == token
    override fun hashCode() = token.hashCode()
    companion object {
        fun of(v: JSONObject) = Me(v.getString("id"), v.getString("name"), v.getString("mail"), v.getString("device"), v.getString("token"), Keys.unb64(v.getString("key")), Pair2(Keys.private_(Keys.unb64(v.getString("secret"))), v.getString("public")))
    }
}
