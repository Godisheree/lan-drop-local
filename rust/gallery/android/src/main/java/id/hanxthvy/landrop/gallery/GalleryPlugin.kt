package id.hanxthvy.landrop.gallery

import android.Manifest
import android.content.ContentValues
import android.app.Activity
import android.content.pm.PackageManager
import android.media.MediaScannerConnection
import android.os.Build
import android.os.Environment
import android.provider.MediaStore
import app.tauri.annotation.Command
import app.tauri.annotation.InvokeArg
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin
import java.io.File
import kotlin.concurrent.thread

@InvokeArg
class PublishArgs {
  lateinit var path: String
  lateinit var name: String
  lateinit var mime: String
  lateinit var collection: String
  lateinit var relativeDir: String
}

/**
 * Memindahkan berkas hasil terima ke koleksi media Android.
 *
 * Android 10 ke atas memakai MediaStore dengan RELATIVE_PATH dan tidak butuh
 * izin apa pun, karena aplikasi menulis berkas miliknya sendiri. Android 9 ke
 * bawah belum punya RELATIVE_PATH: berkas ditulis langsung ke folder publik
 * lalu dipindai MediaScanner, dan itu menuntut WRITE_EXTERNAL_STORAGE —
 * izinnya sudah diminta MainActivity saat aplikasi dibuka.
 */
@TauriPlugin
class GalleryPlugin(private val activity: Activity) : Plugin(activity) {
  @Command
  fun publish(invoke: Invoke) {
    val args = invoke.parseArgs(PublishArgs::class.java)
    thread(name = "landrop-gallery") {
      try {
        val source = File(args.path)
        if (!source.isFile) {
          invoke.reject("berkas sumber tidak ada: ${args.path}")
          return@thread
        }
        val result =
          if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            publishScoped(args, source)
          } else {
            publishLegacy(args, source)
          }
        invoke.resolve(JSObject().put("location", result.first).put("uri", result.second))
      } catch (err: Throwable) {
        android.util.Log.w("LanDrop", "galeri gagal: ${err.message}", err)
        invoke.reject("gagal menyimpan ke galeri: ${err.message}")
      }
    }
  }

  /** Android 10+ — MediaStore menyalin, lalu sumbernya dihapus. */
  private fun publishScoped(args: PublishArgs, source: File): Pair<String, String> {
    val resolver = activity.contentResolver
    val target =
      when (args.collection) {
        "images" -> MediaStore.Images.Media.getContentUri(MediaStore.VOLUME_EXTERNAL_PRIMARY)
        "video" -> MediaStore.Video.Media.getContentUri(MediaStore.VOLUME_EXTERNAL_PRIMARY)
        "audio" -> MediaStore.Audio.Media.getContentUri(MediaStore.VOLUME_EXTERNAL_PRIMARY)
        else -> MediaStore.Downloads.getContentUri(MediaStore.VOLUME_EXTERNAL_PRIMARY)
      }

    val pending =
      ContentValues().apply {
        put(MediaStore.MediaColumns.DISPLAY_NAME, args.name)
        put(MediaStore.MediaColumns.MIME_TYPE, args.mime)
        put(MediaStore.MediaColumns.RELATIVE_PATH, args.relativeDir)
        put(MediaStore.MediaColumns.IS_PENDING, 1)
      }

    val uri =
      resolver.insert(target, pending)
        ?: throw IllegalStateException("MediaStore menolak berkas ${args.name}")

    try {
      val out =
        resolver.openOutputStream(uri) ?: throw IllegalStateException("MediaStore tidak memberi stream")
      out.use { stream -> source.inputStream().use { it.copyTo(stream) } }
      val done = ContentValues().apply { put(MediaStore.MediaColumns.IS_PENDING, 0) }
      resolver.update(uri, done, null, null)
    } catch (err: Throwable) {
      // Jangan tinggalkan entri menggantung di galeri pengguna.
      runCatching { resolver.delete(uri, null, null) }
      throw err
    }

    val finalName =
      resolver
        .query(uri, arrayOf(MediaStore.MediaColumns.DISPLAY_NAME), null, null, null)
        ?.use { cursor -> if (cursor.moveToFirst()) cursor.getString(0) else null }
        ?: args.name

    source.delete()
    val location = "${Environment.getExternalStorageDirectory()}/${args.relativeDir}/$finalName"
    return location to uri.toString()
  }

  /** Android 9 ke bawah — tulis ke folder publik, lalu minta media scan. */
  @Suppress("DEPRECATION")
  private fun publishLegacy(args: PublishArgs, source: File): Pair<String, String> {
    if (activity.checkSelfPermission(Manifest.permission.WRITE_EXTERNAL_STORAGE) !=
      PackageManager.PERMISSION_GRANTED) {
      throw SecurityException("izin penyimpanan belum diberikan")
    }
    val root =
      when (args.collection) {
        "images" -> Environment.DIRECTORY_PICTURES
        "video" -> Environment.DIRECTORY_MOVIES
        "audio" -> Environment.DIRECTORY_MUSIC
        else -> Environment.DIRECTORY_DOWNLOADS
      }
    val folder = args.relativeDir.removePrefix("$root/").ifEmpty { "LAN DROP" }
    val dir = File(Environment.getExternalStoragePublicDirectory(root), folder)
    if (!dir.exists() && !dir.mkdirs()) {
      throw IllegalStateException("folder ${dir.absolutePath} tidak bisa dibuat")
    }

    var target = File(dir, args.name)
    var index = 1
    val stem = args.name.substringBeforeLast('.', args.name)
    val ext = args.name.substringAfterLast('.', "").let { if (it.isEmpty()) "" else ".$it" }
    while (target.exists() && index < 10_000) {
      target = File(dir, "$stem ($index)$ext")
      index += 1
    }

    source.copyTo(target, overwrite = false)
    MediaScannerConnection.scanFile(activity, arrayOf(target.absolutePath), arrayOf(args.mime), null)
    source.delete()
    return target.absolutePath to ""
  }
}
