package io.github.ddyakovlev1.voicebridge.asr

import android.content.Context
import io.github.ddyakovlev1.voicebridge.lang.Lang
import java.io.File
import java.io.FileInputStream
import java.io.IOException
import java.nio.ByteBuffer
import java.nio.channels.FileChannel

/**
 * Модель из несжатых assets `model/…`: файл отображается в память прямо из APK, без копии на диск.
 * Если отобразить нельзя (ресурс сжат или система не даёт `openFd`), модель один раз копируется
 * в `noBackupFilesDir/model` и отображается оттуда.
 */
class ApkModelSource(private val context: Context) : ModelSource {
    override fun encoder() = map(ModelFiles.ENCODER)
    override fun decoder() = map(ModelFiles.DECODER)
    override fun joint() = map(ModelFiles.JOINT)

    override fun vocab(): List<String> = try {
        context.assets.open("$ASSET_DIR/${ModelFiles.VOCAB}").bufferedReader(Charsets.UTF_8).use { reader ->
            reader.readLines().filter { it.isNotEmpty() }
        }
    } catch (e: IOException) {
        throw missing(ModelFiles.VOCAB, e)
    }

    private fun map(name: String): ByteBuffer =
        try {
            mapFromApk(name)
        } catch (e: IOException) {
            mapFromCopy(name)
        }

    private fun mapFromApk(name: String): ByteBuffer =
        context.assets.openFd("$ASSET_DIR/$name").use { fd ->
            FileInputStream(fd.fileDescriptor).use { stream ->
                stream.channel.map(FileChannel.MapMode.READ_ONLY, fd.startOffset, fd.declaredLength)
            }
        }

    private fun mapFromCopy(name: String): ByteBuffer {
        val dir = File(context.noBackupFilesDir, ASSET_DIR).apply { mkdirs() }
        val target = File(dir, name)
        try {
            val size = context.assets.openFd("$ASSET_DIR/$name").use { it.length }
            if (!target.isFile || target.length() != size) copy(name, target)
        } catch (e: IOException) {
            // ресурс сжат: размер заранее неизвестен, копируем безусловно
            if (!target.isFile) copy(name, target)
        }
        return try {
            FileInputStream(target).use { it.channel.map(FileChannel.MapMode.READ_ONLY, 0, target.length()) }
        } catch (e: IOException) {
            throw missing(name, e)
        }
    }

    private fun copy(name: String, target: File) {
        val temp = File(target.parentFile, "$name.part")
        try {
            context.assets.open("$ASSET_DIR/$name").use { input ->
                temp.outputStream().use { output -> input.copyTo(output) }
            }
        } catch (e: IOException) {
            temp.delete()
            throw missing(name, e)
        }
        if (!temp.renameTo(target)) {
            temp.delete()
            throw missing(name, null)
        }
    }

    private fun missing(name: String, cause: Throwable?) = AsrException(
        Lang.tr("Не найден файл модели ", "Model file not found ") + name,
        cause,
    )

    private companion object {
        const val ASSET_DIR = "model"
    }
}
