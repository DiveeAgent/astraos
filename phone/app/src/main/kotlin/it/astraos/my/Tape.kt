package it.astraos.my

import android.annotation.SuppressLint
import android.media.AudioAttributes
import android.media.AudioFormat
import android.media.AudioPlaybackCaptureConfiguration
import android.media.AudioRecord
import android.media.projection.MediaProjection
import android.os.Build
import android.os.SystemClock
import androidx.annotation.RequiresApi

/** What the phone plays: 48000 a second, two channels, 20 ms a piece. An app may forbid it (some with bought films and music do). */
@RequiresApi(29) @SuppressLint("MissingPermission") class Tape(private val p: MediaProjection) {
    private var r = open()
    private fun open() = AudioRecord.Builder().setAudioFormat(AudioFormat.Builder().setSampleRate(48000).setEncoding(AudioFormat.ENCODING_PCM_16BIT).setChannelMask(AudioFormat.CHANNEL_IN_STEREO).build()).setBufferSizeInBytes(maxOf(PIECE * 8, AudioRecord.getMinBufferSize(48000, AudioFormat.CHANNEL_IN_STEREO, AudioFormat.ENCODING_PCM_16BIT)))
        .setAudioPlaybackCaptureConfig(AudioPlaybackCaptureConfiguration.Builder(p).addMatchingUsage(AudioAttributes.USAGE_MEDIA).addMatchingUsage(AudioAttributes.USAGE_GAME).addMatchingUsage(AudioAttributes.USAGE_UNKNOWN).build()).build()
    /** Until it is over. Silence is not sent, but for a beat now and then: so the computer knows that we are there. */
    fun run(over: () -> Boolean, full: () -> Boolean, put: (Int, ByteArray, Int) -> Unit) { val b = ByteArray(PIECE); var heard = 0L; var beat = 0L; var anew = 0L; val loud = Hub.app.getSystemService(android.media.AudioManager::class.java)
        try { r.startRecording(); while (!over()) { var k = 0; while (k < PIECE) { val n = r.read(b, k, PIECE - k); if (n < 0) return; if (n == 0) { if (over()) return; Thread.sleep(4) }; k += n }
            val t = SystemClock.elapsedRealtime(); if (b.any { it != 0.toByte() }) heard = t
            // (something plays, and nothing of it arrives: the recorder is made anew, now and then)
            if (heard > 0 && t - heard > 3000 && t - anew > 10_000 && loud.isMusicActive) { anew = t; runCatching { open().also { n -> runCatching { r.stop() }; r.release(); r = n; n.startRecording() } }.onFailure { Log.w("tape", it) } }
            if (full()) continue; if (t - heard < 1000 || t - beat > 5000) { beat = t; put(5, b, PIECE) } } } finally { runCatching { r.stop() }; r.release() } }
    companion object { private const val PIECE = 3840; val can get() = Build.VERSION.SDK_INT >= 29 }
}
