package io.github.ddyakovlev1.voicebridge.asr

import ai.onnxruntime.OnnxJavaType
import ai.onnxruntime.OnnxTensor
import ai.onnxruntime.OrtEnvironment
import ai.onnxruntime.OrtException
import ai.onnxruntime.OrtSession
import ai.onnxruntime.TensorInfo
import io.github.ddyakovlev1.voicebridge.lang.Lang
import java.nio.ByteBuffer
import java.nio.FloatBuffer
import java.nio.IntBuffer
import java.nio.LongBuffer

/**
 * Загруженная модель GigaAM-v4 e2e RNN-T (int8) на ONNX Runtime, только процессор.
 * Повторяет `src/asr/mod.rs`. Закрытие освобождает занятую моделью память.
 * Единственное место, которое знает про ONNX Runtime.
 */
class Engine private constructor(
    private val env: OrtEnvironment,
    private val encoder: OrtSession,
    private val decoder: OrtSession,
    private val joint: OrtSession,
    private val tokens: List<String>,
    private val blank: Int,
) : AutoCloseable {

    companion object {
        private const val HIDDEN = 320
        private const val MAX_TOKENS_PER_FRAME = 10

        fun load(source: ModelSource): Engine {
            val vocabulary = parseVocabulary(source.vocab())
            val env = OrtEnvironment.getEnvironment()
            val sessions = ArrayList<OrtSession>(3)
            try {
                for (model in listOf(source.encoder(), source.decoder(), source.joint())) {
                    sessions.add(createSession(env, model))
                }
            } catch (e: OrtException) {
                sessions.forEach { it.close() }
                throw modelError(e)
            } catch (e: Throwable) {
                sessions.forEach { it.close() }
                throw e
            }
            return Engine(env, sessions[0], sessions[1], sessions[2], vocabulary.first, vocabulary.second)
        }

        /** Опции как на ПК: без арены и memory pattern, потоки не крутятся вхолостую. */
        private fun createSession(env: OrtEnvironment, model: ByteBuffer): OrtSession =
            OrtSession.SessionOptions().use { options ->
                options.setCPUArenaAllocator(false)
                options.setMemoryPatternOptimization(false)
                options.addConfigEntry("session.intra_op.allow_spinning", "0")
                env.createSession(model, options)
            }

        /** Строки `<токен> <номер>`, номера подряд с 0; возвращает токены и номер `<blk>`. */
        private fun parseVocabulary(lines: List<String>): Pair<List<String>, Int> {
            val broken = {
                AsrException(
                    Lang.tr("Испорчен словарь модели ", "Corrupted model vocabulary ") + ModelFiles.VOCAB,
                )
            }
            val tokens = ArrayList<String>(lines.size)
            for (line in lines) {
                if (line.isEmpty()) continue
                val space = line.lastIndexOf(' ')
                if (space < 0) throw broken()
                if (line.substring(space + 1).toIntOrNull() != tokens.size) throw broken()
                tokens.add(line.substring(0, space).replace('▁', ' '))
            }
            val blank = tokens.indexOf("<blk>")
            if (blank < 0) throw broken()
            return Pair(tokens, blank)
        }

        private fun modelError(e: Exception) = AsrException(
            Lang.tr("Ошибка ONNX Runtime", "ONNX Runtime error") + ": " + e.message,
            e,
        )
    }

    /**
     * Звук 16 кГц моно в диапазоне [-1, 1]. Возвращает сырой текст модели;
     * длинную запись режет по паузам сам.
     */
    fun transcribe(samples: FloatArray): String {
        try {
            val text = StringBuilder()
            for (chunk in Chunks.split(samples)) {
                val part = transcribeChunk(chunk)
                if (text.isNotEmpty() && part.isNotEmpty()) text.append(' ')
                text.append(part)
            }
            return text.toString()
        } catch (e: OrtException) {
            throw modelError(e)
        }
    }

    override fun close() {
        encoder.close()
        decoder.close()
        joint.close()
    }

    private fun transcribeChunk(samples: FloatArray): String {
        val mel = MelFeatures.compute(samples)
        val frames = mel[0].size
        if (frames == 0) return ""
        val encoded = encode(mel, frames)
        return detokenize(decode(encoded))
    }

    /** Кадры энкодера, каждый — вектор из `size` чисел. */
    private class Encoded(val data: FloatArray, val size: Int, val steps: Int)

    private fun encode(mel: Array<FloatArray>, frames: Int): Encoded {
        val flat = FloatArray(MelFeatures.N_MELS * frames)
        for (m in 0 until MelFeatures.N_MELS) mel[m].copyInto(flat, m * frames)
        floatTensor(flat, longArrayOf(1, MelFeatures.N_MELS.toLong(), frames.toLong())).use { signal ->
            intTensor(encoder, "length", longArrayOf(1), frames.toLong()).use { length ->
                encoder.run(mapOf("audio_signal" to signal, "length" to length)).use { outputs ->
                    val encodedTensor = outputs.get("encoded").get() as OnnxTensor
                    val shape = (encodedTensor.info as TensorInfo).shape
                    val size = shape[1].toInt()
                    val total = shape[2].toInt()
                    val lengthTensor = outputs.get("encoded_len").get() as OnnxTensor
                    val steps = minOf(
                        if ((lengthTensor.info as TensorInfo).type == OnnxJavaType.INT32) {
                            lengthTensor.intBuffer.get(0)
                        } else {
                            lengthTensor.longBuffer.get(0).toInt()
                        },
                        total,
                    )
                    // [D, T'] -> [T', D]
                    val source = encodedTensor.floatBuffer
                    val data = FloatArray(steps * size)
                    for (t in 0 until steps) {
                        for (d in 0 until size) data[t * size + d] = source.get(d * total + t)
                    }
                    return Encoded(data, size, steps)
                }
            }
        }
    }

    /** Шаг декодера: выход и новое состояние. */
    private fun predict(token: Int, h: FloatArray, c: FloatArray): Array<FloatArray> {
        intTensor(decoder, "x", longArrayOf(1, 1), token.toLong()).use { x ->
            floatTensor(h, longArrayOf(1, 1, HIDDEN.toLong())).use { hTensor ->
                floatTensor(c, longArrayOf(1, 1, HIDDEN.toLong())).use { cTensor ->
                    decoder.run(mapOf("x" to x, "h.1" to hTensor, "c.1" to cTensor)).use { outputs ->
                        return arrayOf("dec", "h", "c").map { name ->
                            val buffer = (outputs.get(name).get() as OnnxTensor).floatBuffer
                            FloatArray(buffer.remaining()).also { buffer.get(it) }
                        }.toTypedArray()
                    }
                }
            }
        }
    }

    /** Самый вероятный токен для пары «кадр энкодера — выход декодера». */
    private fun bestToken(enc: OnnxTensor, predicted: FloatArray): Int {
        floatTensor(predicted, longArrayOf(1, predicted.size.toLong(), 1)).use { dec ->
            joint.run(mapOf("enc" to enc, "dec" to dec)).use { outputs ->
                val logits = (outputs.get("joint").get() as OnnxTensor).floatBuffer
                var best = blank
                var bestValue = Float.NEGATIVE_INFINITY
                var index = 0
                var first = true
                while (logits.hasRemaining()) {
                    val value = logits.get()
                    // как max_by в Rust: из равных берётся последний
                    if (first || value >= bestValue) {
                        best = index
                        bestValue = value
                        first = false
                    }
                    index++
                }
                return best
            }
        }
    }

    /** Жадное декодирование RNN-T. */
    private fun decode(encoded: Encoded): List<Int> {
        val zeros = FloatArray(HIDDEN)
        // состояние меняется только после небланкового токена
        var (predicted, h, c) = predict(blank, zeros, zeros)
        val ids = ArrayList<Int>()
        for (t in 0 until encoded.steps) {
            val frame = encoded.data.copyOfRange(t * encoded.size, (t + 1) * encoded.size)
            floatTensor(frame, longArrayOf(1, encoded.size.toLong(), 1)).use { enc ->
                for (step in 0 until MAX_TOKENS_PER_FRAME) {
                    val token = bestToken(enc, predicted)
                    if (token == blank) break
                    ids.add(token)
                    val next = predict(token, h, c)
                    predicted = next[0]
                    h = next[1]
                    c = next[2]
                }
            }
        }
        return ids
    }

    private fun detokenize(ids: List<Int>): String =
        ids.mapNotNull { tokens.getOrNull(it) }.joinToString("").trim()

    private fun floatTensor(data: FloatArray, shape: LongArray): OnnxTensor =
        OnnxTensor.createTensor(env, FloatBuffer.wrap(data), shape)

    /** Целочисленный вход того типа, который объявлен в самой модели. */
    private fun intTensor(session: OrtSession, name: String, shape: LongArray, value: Long): OnnxTensor {
        val declared = (session.inputInfo[name]?.info as? TensorInfo)?.type
        return if (declared == OnnxJavaType.INT32) {
            OnnxTensor.createTensor(env, IntBuffer.wrap(IntArray(shape.fold(1L) { a, b -> a * b }.toInt()) { value.toInt() }), shape)
        } else {
            OnnxTensor.createTensor(env, LongBuffer.wrap(LongArray(shape.fold(1L) { a, b -> a * b }.toInt()) { value }), shape)
        }
    }
}
