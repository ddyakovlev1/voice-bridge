package io.github.ddyakovlev1.voicebridge.debug

import java.io.File
import java.nio.ByteBuffer
import java.nio.ByteOrder

/** Читает wav 16 кГц: моно, 16-битный целый или 32-битный вещественный. Только для отладки. */
object WavReader {
    fun read(file: File): FloatArray {
        val bytes = ByteBuffer.wrap(file.readBytes()).order(ByteOrder.LITTLE_ENDIAN)
        require(bytes.remaining() >= 12 && tag(bytes, 0) == "RIFF" && tag(bytes, 8) == "WAVE") { "не wav: $file" }
        var pos = 12
        var format = 0
        var channels = 0
        var rate = 0
        var bits = 0
        while (pos + 8 <= bytes.limit()) {
            val id = tag(bytes, pos)
            val size = bytes.getInt(pos + 4)
            val body = pos + 8
            if (id == "fmt ") {
                format = bytes.getShort(body).toInt()
                channels = bytes.getShort(body + 2).toInt()
                rate = bytes.getInt(body + 4)
                bits = bytes.getShort(body + 14).toInt()
            } else if (id == "data") {
                require(channels == 1 && rate == 16000) { "нужен моно 16 кГц, а тут $channels канала, $rate Гц" }
                val length = minOf(size, bytes.limit() - body)
                return when {
                    format == 1 && bits == 16 -> FloatArray(length / 2) { bytes.getShort(body + it * 2) / 32768f }
                    format == 3 && bits == 32 -> FloatArray(length / 4) { bytes.getFloat(body + it * 4) }
                    else -> throw IllegalArgumentException("формат wav не поддержан: $format/$bits")
                }
            }
            pos = body + size + (size and 1)
        }
        throw IllegalArgumentException("в wav нет данных: $file")
    }

    private fun tag(bytes: ByteBuffer, at: Int) = String(ByteArray(4) { bytes.get(at + it) }, Charsets.US_ASCII)
}
