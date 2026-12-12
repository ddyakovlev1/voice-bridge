package io.github.ddyakovlev1.voicebridge.asr

import io.github.ddyakovlev1.voicebridge.lang.Lang
import java.io.File
import java.io.RandomAccessFile
import java.nio.ByteBuffer
import java.nio.channels.FileChannel

/** Ошибка распознавания с текстом, готовым для показа пользователю. */
class AsrException(message: String, cause: Throwable? = null) : Exception(message, cause)

/** Имена файлов модели (те же, что в `setup.ps1`). */
object ModelFiles {
    const val ENCODER = "v4_rnnt_encoder.int8.onnx"
    const val DECODER = "v4_rnnt_e2e_decoder.int8.onnx"
    const val JOINT = "v4_rnnt_e2e_joint.int8.onnx"
    const val VOCAB = "v4_rnnt_e2e_vocab.txt"
}

/** Откуда [Engine] берёт модель. Буферы модели прямые (direct), как требует ONNX Runtime. */
interface ModelSource {
    fun encoder(): ByteBuffer
    fun decoder(): ByteBuffer
    fun joint(): ByteBuffer

    /** Строки словаря `<токен> <номер>`, пустые отброшены. */
    fun vocab(): List<String>
}

/** Модель в каталоге на диске (для JVM-тестов: `dist/model`); файлы отображаются в память. */
class FileModelSource(private val dir: File) : ModelSource {
    override fun encoder() = map(ModelFiles.ENCODER)
    override fun decoder() = map(ModelFiles.DECODER)
    override fun joint() = map(ModelFiles.JOINT)
    override fun vocab(): List<String> =
        file(ModelFiles.VOCAB).readLines(Charsets.UTF_8).filter { it.isNotEmpty() }

    private fun file(name: String): File {
        val file = File(dir, name)
        if (!file.isFile) {
            throw AsrException(
                Lang.tr("Не найден файл модели ", "Model file not found ") + file.path,
            )
        }
        return file
    }

    private fun map(name: String): ByteBuffer =
        RandomAccessFile(file(name), "r").use { raf ->
            raf.channel.map(FileChannel.MapMode.READ_ONLY, 0, raf.length())
        }
}
