package io.github.ddyakovlev1.voicebridge.asr

import io.github.ddyakovlev1.voicebridge.text.Cleanup
import java.io.File
import java.nio.ByteBuffer
import java.nio.ByteOrder
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith

/** Нужны `dist\model` (setup.ps1) и образец распознавания из репозитория. */
class EngineTest {
    companion object {
        private val modelDir = File("../../dist/model")
        private val sample = File("../../tests/fixtures/privet-16k-mono.wav")
        val engine: Engine by lazy { Engine.load(FileModelSource(modelDir)) }

        /** WAV PCM16 mono 16 кГц: идём по блокам, `fmt ` бывает и длиннее 16 байт. */
        fun readWav(file: File): FloatArray {
            val bytes = ByteBuffer.wrap(file.readBytes()).order(ByteOrder.LITTLE_ENDIAN)
            var pos = 12
            while (pos + 8 <= bytes.limit()) {
                val id = String(ByteArray(4) { bytes.get(pos + it) }, Charsets.US_ASCII)
                val size = bytes.getInt(pos + 4)
                if (id == "data") {
                    return FloatArray(size / 2) { bytes.getShort(pos + 8 + 2 * it) / 32768f }
                }
                pos += 8 + size + (size and 1)
            }
            error("нет блока data")
        }
    }

    @Test
    fun theSampleGivesTheSameTextAsTheDesktopProgram() {
        // dist\voice-bridge.exe --transcribe tests\fixtures\privet-16k-mono.wav
        val text = Cleanup.clean(engine.transcribe(readWav(sample)))
        assertEquals("Привет. Это проверка распознавания речи.", text)
    }

    @Test
    fun theSamePhraseTwiceInOneRecordingIsRecognizedTwice() {
        val wav = readWav(sample)
        val pause = FloatArray(16000)
        val text = Cleanup.clean(engine.transcribe(wav + pause + wav))
        assertEquals("Привет. Это проверка распознавания речи. Привет. Это проверка распознавания речи.", text)
    }

    @Test
    fun silenceGivesNothing() {
        // как у exe: тишина в секунду длиной даёт пустую строку
        assertEquals("", engine.transcribe(FloatArray(16000)))
    }

    @Test
    fun tooShortInputGivesNothing() {
        assertEquals("", engine.transcribe(FloatArray(300)))
    }

    @Test
    fun aMissingModelFileIsAReadableError() {
        val error = assertFailsWith<AsrException> { Engine.load(FileModelSource(File("no-such-model-dir"))) }
        kotlin.test.assertTrue(error.message!!.contains("no-such-model-dir"))
    }
}
