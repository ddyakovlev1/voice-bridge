package io.github.ddyakovlev1.voicebridge.service

import android.content.Context
import android.os.Handler
import android.os.Looper
import io.github.ddyakovlev1.voicebridge.asr.ApkModelSource
import io.github.ddyakovlev1.voicebridge.asr.AsrException
import io.github.ddyakovlev1.voicebridge.asr.Engine
import io.github.ddyakovlev1.voicebridge.lang.Lang
import java.util.concurrent.LinkedBlockingQueue
import java.util.concurrent.TimeUnit

/** То, что умеет распознавать и освобождается закрытием; в службе — обёртка над `Engine`. */
interface Recognizer : AutoCloseable {
    fun transcribe(samples: FloatArray): String
}

/** Ответы рабочей нити. Все приходят в главной нити (через `post` воркера), в порядке заданий. */
interface RecognitionListener {
    /** Модель начала загружаться. */
    fun onLoading()

    /** Загрузка кончилась; [error] — слова для пользователя, если не вышло. */
    fun onLoaded(error: String?)

    /** Запись [jobId] распознана: сырой текст модели (может быть пустым). */
    fun onRecognized(jobId: Long, text: String)

    /** Запись [jobId] не распознана. */
    fun onFailed(jobId: Long, message: String)
}

/**
 * Нить с моделью: загрузка по [preload] (пока человек говорит), распознавание записей по очереди,
 * тексты приходят по порядку, выгрузка через [idleUnloadMs] простоя, если [unloadIdle] включено.
 * Выгрузка закрывает `Engine` и отпускает все ссылки на него; буферы модели нигде не копятся —
 * источник создаётся заново при каждой загрузке.
 */
class RecognitionWorker(
    private val listener: RecognitionListener,
    private val createRecognizer: () -> Recognizer,
    private val post: (Runnable) -> Unit,
    @Volatile var unloadIdle: Boolean = true,
    private val idleUnloadMs: Long = IDLE_UNLOAD_MS,
) {
    private sealed interface Task {
        data object Preload : Task
        data object Wake : Task
        class Transcribe(val jobId: Long, val samples: FloatArray) : Task
        data object Stop : Task
    }

    private val queue = LinkedBlockingQueue<Task>()
    private var recognizer: Recognizer? = null // только рабочая нить
    private var lastUsedAt = 0L
    private val thread = Thread(::loop, "voice-bridge-recognizer").also { it.isDaemon = true }

    @Volatile
    var isLoaded = false
        private set

    /** Сколько раз модель выгружалась за простой (для проверки). */
    @Volatile
    var unloadCount = 0
        private set

    constructor(context: Context, listener: RecognitionListener, unloadIdle: Boolean) : this(
        listener = listener,
        createRecognizer = {
            val engine = Engine.load(ApkModelSource(context.applicationContext))
            object : Recognizer {
                override fun transcribe(samples: FloatArray) = engine.transcribe(samples)
                override fun close() = engine.close()
            }
        },
        post = Handler(Looper.getMainLooper())::post,
        unloadIdle = unloadIdle,
    )

    fun start() = thread.start()

    /** Начать грузить модель (когда начинается запись). */
    fun preload() = queue.put(Task.Preload)

    fun submit(jobId: Long, samples: FloatArray) = queue.put(Task.Transcribe(jobId, samples))

    /** Переключатель выгрузки изменился: нить пересчитает ожидание. */
    fun refreshUnloadSetting() = queue.put(Task.Wake)

    /**
     * Просит нить закончить: она закроет модель, как только дойдёт до этого задания. Не ждёт —
     * зовётся из главной нити службы, а распознавание может идти минутами.
     */
    fun shutdown() {
        queue.put(Task.Stop)
    }

    /** Ждёт конца нити не дольше [timeoutMs] (для проверок). */
    fun join(timeoutMs: Long) = thread.join(timeoutMs)

    private fun loop() {
        lastUsedAt = System.nanoTime()
        while (true) {
            val task = nextTask()
            if (task == null) {
                unload()
                continue
            }
            when (task) {
                Task.Stop -> {
                    closeRecognizer()
                    return
                }
                Task.Wake -> {}
                Task.Preload -> {
                    lastUsedAt = System.nanoTime()
                    ensureLoaded()
                }
                is Task.Transcribe -> transcribe(task)
            }
        }
    }

    /** Следующее задание; `null` — простоя набежало достаточно, пора выгружать модель. */
    private fun nextTask(): Task? {
        if (recognizer == null || !unloadIdle) return queue.take()
        val idleNs = TimeUnit.MILLISECONDS.toNanos(idleUnloadMs)
        val left = lastUsedAt + idleNs - System.nanoTime()
        if (left <= 0) return if (queue.isEmpty()) null else queue.take()
        return queue.poll(left, TimeUnit.NANOSECONDS)
            ?: if (System.nanoTime() - lastUsedAt >= idleNs) null else Task.Wake
    }

    private fun transcribe(task: Task.Transcribe) {
        val error = ensureLoaded()
        val current = recognizer
        if (current == null) {
            val message = error ?: loadFailedMessage()
            post(Runnable { listener.onFailed(task.jobId, message) })
            return
        }
        try {
            val text = current.transcribe(task.samples)
            post(Runnable { listener.onRecognized(task.jobId, text) })
        } catch (e: AsrException) {
            post(Runnable { listener.onFailed(task.jobId, e.message ?: recognitionFailedMessage()) })
        } catch (e: OutOfMemoryError) {
            // телефону не хватило памяти на разбор записи: модель оставляем, запись пропадает
            post(Runnable { listener.onFailed(task.jobId, memoryMessage()) })
        } catch (e: Throwable) {
            // любая другая беда (в том числе Error) не должна убить нить: следующая запись жива
            post(Runnable { listener.onFailed(task.jobId, recognitionFailedMessage()) })
        }
        lastUsedAt = System.nanoTime()
    }

    /** Загружает модель, если её нет; возвращает текст ошибки или `null`. */
    private fun ensureLoaded(): String? {
        if (recognizer != null) return null
        post(Runnable { listener.onLoading() })
        var error: String? = null
        try {
            recognizer = createRecognizer()
            isLoaded = true
        } catch (e: AsrException) {
            error = e.message ?: loadFailedMessage()
        } catch (e: OutOfMemoryError) {
            error = memoryMessage()
        } catch (e: Throwable) {
            // например UnsatisfiedLinkError, если нативная библиотека не нашлась
            error = loadFailedMessage()
        }
        post(Runnable { listener.onLoaded(error) })
        return error
    }

    private fun unload() {
        if (recognizer == null) return
        closeRecognizer()
        unloadCount++
        // отображённые в память файлы модели отпускаются сборщиком мусора
        System.gc()
    }

    private fun closeRecognizer() {
        val current = recognizer ?: return
        recognizer = null
        isLoaded = false
        try {
            current.close()
        } catch (e: Throwable) {
            // закрывать больше нечем
        }
    }

    private fun loadFailedMessage() = Lang.tr("Не удалось загрузить модель", "Could not load the model")
    private fun recognitionFailedMessage() = Lang.tr("Не удалось распознать речь", "Could not recognize speech")
    private fun memoryMessage() = Lang.tr("Не хватает памяти для распознавания", "Not enough memory to recognize")

    companion object {
        /** Простой до выгрузки модели, 10 минут, как на ПК. */
        const val IDLE_UNLOAD_MS = 600_000L
    }
}
