package io.github.ddyakovlev1.voicebridge.audio

import android.Manifest
import android.content.Context
import android.content.pm.PackageManager
import android.media.AudioFormat
import android.media.AudioRecord
import android.media.MediaRecorder

/** Чем кончилась попытка начать запись. */
enum class StartResult { Ok, NoPermission, Busy }

/**
 * Запись с микрофона: 16 кГц, моно, `VOICE_RECOGNITION`. Нить чтения копит отсчёты (не больше
 * [AudioRules.MAX_SECONDS] секунд) и держит громкость последнего окна для индикатора.
 * Зовётся с главной нити; один экземпляр — одна запись за раз.
 */
class Recorder(private val context: Context) {
    private val lock = Any()
    private var record: AudioRecord? = null
    private var thread: Thread? = null
    private var samples = FloatArray(SAMPLE_RATE * 10)
    private var count = 0

    @Volatile
    private var level = 0f

    @Volatile
    private var running = false

    @Volatile
    private var failed = false

    fun start(): StartResult {
        if (running) return StartResult.Busy
        if (context.checkSelfPermission(Manifest.permission.RECORD_AUDIO) != PackageManager.PERMISSION_GRANTED) {
            return StartResult.NoPermission
        }
        val minBytes = AudioRecord.getMinBufferSize(
            SAMPLE_RATE,
            AudioFormat.CHANNEL_IN_MONO,
            AudioFormat.ENCODING_PCM_FLOAT,
        )
        if (minBytes <= 0) return StartResult.Busy
        val bufferBytes = maxOf(minBytes, WINDOW * 4 * 4)
        val audio = try {
            AudioRecord.Builder()
                .setAudioSource(MediaRecorder.AudioSource.VOICE_RECOGNITION)
                .setAudioFormat(
                    AudioFormat.Builder()
                        .setSampleRate(SAMPLE_RATE)
                        .setChannelMask(AudioFormat.CHANNEL_IN_MONO)
                        .setEncoding(AudioFormat.ENCODING_PCM_FLOAT)
                        .build(),
                )
                .setBufferSizeInBytes(bufferBytes)
                .build()
        } catch (e: SecurityException) {
            return StartResult.NoPermission
        } catch (e: UnsupportedOperationException) {
            return StartResult.Busy
        } catch (e: IllegalArgumentException) {
            return StartResult.Busy
        }
        if (audio.state != AudioRecord.STATE_INITIALIZED) {
            audio.release()
            return StartResult.Busy
        }
        try {
            audio.startRecording()
        } catch (e: IllegalStateException) {
            audio.release()
            return StartResult.Busy
        }
        if (audio.recordingState != AudioRecord.RECORDSTATE_RECORDING) {
            // микрофон держит другое приложение (звонок, другая запись)
            audio.release()
            return StartResult.Busy
        }
        synchronized(lock) { count = 0 }
        level = 0f
        failed = false
        record = audio
        running = true
        thread = Thread(
            { readLoop { chunk -> audio.read(chunk, 0, chunk.size, AudioRecord.READ_BLOCKING) } },
            "voice-bridge-recorder",
        ).also { it.start() }
        return StartResult.Ok
    }

    /** Чтение с микрофона оборвалось с ошибкой, пока запись шла. */
    fun readFailed(): Boolean = failed

    /** Громкость последнего окна, 0..1. */
    fun level(): Float = level

    /** Останавливает запись и отдаёт всё записанное (16 кГц, моно). */
    fun finish(): FloatArray {
        stop()
        synchronized(lock) {
            val out = samples.copyOf(count)
            count = 0
            return out
        }
    }

    /** Останавливает запись и выбрасывает записанное. */
    fun cancel() {
        stop()
        synchronized(lock) { count = 0 }
    }

    private fun stop() {
        running = false
        val audio = record ?: return
        record = null
        try {
            audio.stop()
        } catch (e: IllegalStateException) {
            // уже остановлена системой
        }
        thread?.join(500)
        thread = null
        audio.release()
    }

    /** Для проверок: гонит цикл чтения по [read] вместо микрофона, как после `start()`. */
    internal fun pumpForTest(read: (FloatArray) -> Int) {
        running = true
        failed = false
        readLoop(read)
    }

    private fun readLoop(read: (FloatArray) -> Int) {
        val chunk = FloatArray(WINDOW)
        val limit = SAMPLE_RATE * AudioRules.MAX_SECONDS
        while (running) {
            val n = read(chunk)
            if (n <= 0) {
                // нуль или ошибка: если запись не просили остановить, микрофон отвалился
                if (running) failed = true
                break
            }
            level = AudioRules.level(if (n == chunk.size) chunk else chunk.copyOf(n))
            synchronized(lock) {
                if (count + n > samples.size && samples.size < limit) {
                    samples = samples.copyOf(minOf(limit, maxOf(samples.size * 2, count + n)))
                }
                val room = minOf(n, samples.size - count)
                if (room > 0) {
                    chunk.copyInto(samples, count, 0, room)
                    count += room
                }
            }
        }
    }

    private companion object {
        const val SAMPLE_RATE = 16000

        /** 50 мс, как окно проверки тишины. */
        const val WINDOW = SAMPLE_RATE / 20
    }
}

/** Все отсчёты ровно 0.0: микрофон «включён», но звука системе не отдаёт. */
fun isDigitalSilence(samples: FloatArray): Boolean = samples.isNotEmpty() && samples.all { it == 0f }
