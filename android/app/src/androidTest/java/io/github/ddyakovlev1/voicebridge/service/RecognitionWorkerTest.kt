package io.github.ddyakovlev1.voicebridge.service

import io.github.ddyakovlev1.voicebridge.asr.AsrException
import java.util.concurrent.CopyOnWriteArrayList
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicInteger
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class RecognitionWorkerTest {
    private class Fake(val id: Int) : Recognizer {
        @Volatile var closed = false

        override fun transcribe(samples: FloatArray) = "text-${samples.size}"

        override fun close() {
            closed = true
        }
    }

    private class Recorded : RecognitionListener {
        val events = CopyOnWriteArrayList<String>()
        val latch = CountDownLatch(1)
        var expect = 0

        override fun onLoading() { events += "loading" }
        override fun onLoaded(error: String?) { events += "loaded:${error ?: "ok"}" }
        override fun onRecognized(jobId: Long, text: String) { events += "done:$jobId:$text"; check() }
        override fun onFailed(jobId: Long, message: String) { events += "failed:$jobId:$message"; check() }

        private fun check() {
            if (events.count { it.startsWith("done") || it.startsWith("failed") } >= expect) latch.countDown()
        }
    }

    private val created = CopyOnWriteArrayList<Fake>()
    private var worker: RecognitionWorker? = null

    @After
    fun stop() {
        worker?.shutdown()
        worker?.join(5_000)
    }

    private fun worker(listener: RecognitionListener, idleMs: Long, factory: () -> Recognizer): RecognitionWorker =
        RecognitionWorker(listener, factory, { it.run() }, true, idleMs).also {
            worker = it
            it.start()
        }

    private fun waitFor(timeoutMs: Long = 10_000, condition: () -> Boolean) {
        val end = System.currentTimeMillis() + timeoutMs
        while (!condition() && System.currentTimeMillis() < end) Thread.sleep(20)
        assertTrue("условие не наступило за $timeoutMs мс", condition())
    }

    @Test
    fun textsComeBackInTheOrderOfRecordings() {
        val listener = Recorded().also { it.expect = 3 }
        val w = worker(listener, 60_000) { Fake(created.size).also { created += it } }
        w.preload()
        w.submit(1, FloatArray(10))
        w.submit(2, FloatArray(20))
        w.submit(3, FloatArray(30))
        assertTrue(listener.latch.await(10, TimeUnit.SECONDS))
        assertEquals(
            listOf("loading", "loaded:ok", "done:1:text-10", "done:2:text-20", "done:3:text-30"),
            listener.events.toList(),
        )
        assertEquals(1, created.size)
    }

    @Test
    fun idleUnloadClosesTheEngineAndDropsIt() {
        val listener = Recorded().also { it.expect = 1 }
        val w = worker(listener, 150) { Fake(created.size).also { created += it } }
        w.submit(1, FloatArray(5))
        assertTrue(listener.latch.await(10, TimeUnit.SECONDS))
        assertTrue(w.isLoaded)
        waitFor { w.unloadCount == 1 }
        assertFalse(w.isLoaded)
        assertTrue("Engine должен быть закрыт", created[0].closed)
    }

    @Test
    fun unloadingOffKeepsTheModelLoaded() {
        val listener = Recorded().also { it.expect = 1 }
        val w = worker(listener, 100) { Fake(created.size).also { created += it } }
        w.unloadIdle = false
        w.refreshUnloadSetting()
        w.submit(1, FloatArray(5))
        assertTrue(listener.latch.await(10, TimeUnit.SECONDS))
        Thread.sleep(500)
        assertTrue(w.isLoaded)
        assertEquals(0, w.unloadCount)
        assertFalse(created[0].closed)
    }

    @Test
    fun anUnloadedModelLoadsAgainForTheNextRecording() {
        val listener = Recorded().also { it.expect = 2 }
        val w = worker(listener, 100) { Fake(created.size).also { created += it } }
        w.submit(1, FloatArray(5))
        waitFor { w.unloadCount == 1 }
        w.submit(2, FloatArray(6))
        assertTrue(listener.latch.await(10, TimeUnit.SECONDS))
        assertEquals(2, created.size)
        assertEquals("done:2:text-6", listener.events.last())
    }

    @Test
    fun aFailedLoadReportsEveryWaitingRecording() {
        val attempts = AtomicInteger()
        val listener = Recorded().also { it.expect = 2 }
        val w = worker(listener, 60_000) {
            attempts.incrementAndGet()
            throw AsrException("нет модели")
        }
        w.preload()
        w.submit(1, FloatArray(5))
        w.submit(2, FloatArray(5))
        assertTrue(listener.latch.await(10, TimeUnit.SECONDS))
        assertTrue(listener.events.contains("loaded:нет модели"))
        assertEquals("failed:1:нет модели", listener.events.first { it.startsWith("failed:1") })
        assertEquals("failed:2:нет модели", listener.events.first { it.startsWith("failed:2") })
        assertFalse(w.isLoaded)
    }
    @Test
    fun aLoadingErrorThatIsNotAnExceptionDoesNotKillTheThread() {
        val attempts = AtomicInteger()
        val listener = Recorded().also { it.expect = 2 }
        val w = worker(listener, 60_000) {
            // как при отсутствии нативной библиотеки onnxruntime
            if (attempts.incrementAndGet() == 1) throw UnsatisfiedLinkError("libonnxruntime.so") else Fake(1)
        }
        w.submit(1, FloatArray(5))
        w.submit(2, FloatArray(7))
        assertTrue(listener.latch.await(10, TimeUnit.SECONDS))
        assertTrue(listener.events.toString(), listener.events.any { it.startsWith("failed:1:") })
        assertEquals("done:2:text-7", listener.events.last())
    }

    @Test
    fun aRecognitionErrorThatIsNotAnExceptionDoesNotKillTheThread() {
        val listener = Recorded().also { it.expect = 2 }
        val w = worker(listener, 60_000) {
            object : Recognizer {
                override fun transcribe(samples: FloatArray): String {
                    if (samples.size == 5) throw StackOverflowError()
                    return "text-${samples.size}"
                }

                override fun close() {}
            }
        }
        w.submit(1, FloatArray(5))
        w.submit(2, FloatArray(7))
        assertTrue(listener.latch.await(10, TimeUnit.SECONDS))
        assertTrue(listener.events.toString(), listener.events.any { it.startsWith("failed:1:") })
        assertEquals("done:2:text-7", listener.events.last())
    }

    @Test
    fun shutdownDoesNotWaitForARecognitionInProgress() {
        val started = CountDownLatch(1)
        val release = CountDownLatch(1)
        val listener = Recorded().also { it.expect = 1 }
        val w = worker(listener, 60_000) {
            object : Recognizer {
                override fun transcribe(samples: FloatArray): String {
                    started.countDown()
                    release.await(30, TimeUnit.SECONDS)
                    return "late"
                }

                override fun close() {}
            }
        }
        w.submit(1, FloatArray(5))
        assertTrue(started.await(10, TimeUnit.SECONDS))
        val begin = System.nanoTime()
        w.shutdown() // главная нить службы зовёт это при выключении
        val tookMs = TimeUnit.NANOSECONDS.toMillis(System.nanoTime() - begin)
        release.countDown()
        assertTrue("shutdown ждал $tookMs мс", tookMs < 500)
    }
}
