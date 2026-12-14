package io.github.ddyakovlev1.voicebridge.audio

import android.Manifest
import android.content.Context
import android.content.pm.PackageManager
import android.media.AudioFormat
import android.media.AudioRecord
import android.media.MediaRecorder

/** Записанное и был ли сбой чтения микрофона до остановки. */
class Recording(val samples: FloatArray, val failed: Boolean)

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
    private var samples = FloatArray(INITIAL_SAMPLES)
    private var count = 0

    @Volatile
    private var level = 0f

    @Volatile
    private var running = false

    @Volatile
    private var failed = false

    /** Остановку попросил сам [Recorder]: ошибки чтения после этого — следствие, а не сбой. */
    @Volatile
    private var stopRequested = false

    /**
     * Номер записи. Нить чтения помнит свой: если `stop()` не дождался её (`join` истёк), а уже
     * началась новая запись, проснувшаяся старая нить не пишет в чужую запись и не выставляет ей сбой.
     */
    @Volatile
    private var generation = 0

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
        val own = begin()
        record = audio
        thread = Thread(
            { readLoop(own) { chunk -> audio.read(chunk, 0, chunk.size, AudioRecord.READ_BLOCKING) } },
            "voice-bridge-recorder",
        ).also { it.start() }
        return StartResult.Ok
    }

    /** Чтение с микрофона оборвалось с ошибкой, пока запись шла. */
    fun readFailed(): Boolean = failed

    /** Громкость последнего окна, 0..1. */
    fun level(): Float = level

    /** Останавливает запись и отдаёт всё записанное (16 кГц, моно) и признак сбоя микрофона. */
    fun finish(): Recording {
        stop()
        synchronized(lock) {
            val out = Recording(samples.copyOf(count), failed)
            reset()
            return out
        }
    }

    /** Останавливает запись и выбрасывает записанное. */
    fun cancel() {
        stop()
        synchronized(lock) { reset() }
    }

    /** Запись забыта; буфер, выросший на длинной записи, возвращается к начальному размеру. */
    private fun reset() {
        count = 0
        if (samples.size > INITIAL_SAMPLES) samples = FloatArray(INITIAL_SAMPLES)
    }

    private fun stop() {
        stopRequested = true
        running = false
        val audio = record ?: return
        record = null
        try {
            audio.stop()
        } catch (e: IllegalStateException) {
            // система уже остановила запись сама (микрофон отобрали): это сбой, а не обычный конец
            failed = true
        }
        thread?.join(500)
        thread = null
        audio.release()
    }

    /** Для проверок: как будто [stop] уже начался, но микрофон ещё не остановлен. */
    internal fun requestStopForTest() {
        stopRequested = true
        running = false
    }

    /** Для проверок: сколько отсчётов сейчас вмещает буфер. */
    internal fun bufferCapacity(): Int = synchronized(lock) { samples.size }

    /** Для проверок: гонит цикл чтения по [read] вместо микрофона, как после `start()`. */
    internal fun pumpForTest(read: (FloatArray) -> Int) {
        readLoop(begin(), read)
    }

    /** Новая запись: свой номер, пустой счёт, ни сбоя, ни просьбы остановиться. */
    private fun begin(): Int = synchronized(lock) {
        generation++
        count = 0
        level = 0f
        failed = false
        stopRequested = false
        running = true
        generation
    }

    private fun readLoop(own: Int, read: (FloatArray) -> Int) {
        val chunk = FloatArray(WINDOW)
        val limit = SAMPLE_RATE * AudioRules.MAX_SECONDS
        while (running && generation == own) {
            val n = read(chunk)
            if (n <= 0) {
                // нуль или ошибка: если остановку не просили, микрофон отвалился; после нашего stop()
                // чтение честно отвечает «неверная операция» — это не сбой, а любая другая ошибка — сбой
                synchronized(lock) {
                    // нить прошлой записи, которую stop() не дождался: новой записи её ошибка не касается
                    if (generation != own) return
                    if (!stopRequested || (n < 0 && n != AudioRecord.ERROR_INVALID_OPERATION)) failed = true
                }
                break
            }
            if (generation != own) return
            level = AudioRules.level(if (n == chunk.size) chunk else chunk.copyOf(n))
            synchronized(lock) {
                if (generation != own) return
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

        /** Начальный буфер — 10 секунд. */
        const val INITIAL_SAMPLES = SAMPLE_RATE * 10

        /** 50 мс, как окно проверки тишины. */
        const val WINDOW = SAMPLE_RATE / 20
    }
}

/** Все отсчёты ровно 0.0: микрофон «включён», но звука системе не отдаёт. */
fun isDigitalSilence(samples: FloatArray): Boolean = samples.isNotEmpty() && samples.all { it == 0f }
