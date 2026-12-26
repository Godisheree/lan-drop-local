package id.hanxthvy.landrop

import android.Manifest
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.net.wifi.WifiManager
import android.os.Build
import android.os.Bundle
import android.provider.Settings
import androidx.activity.enableEdgeToEdge
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat
import java.io.File

class MainActivity : TauriActivity() {
  private var multicastLock: WifiManager.MulticastLock? = null

  override fun onCreate(savedInstanceState: Bundle?) {
    enableEdgeToEdge()

    val recorded =
      runCatching {
        val dir = getExternalFilesDir("Download")
        File(filesDir, SAVE_DIR_MARKER).writeText(dir?.absolutePath.orEmpty())
        dir?.absolutePath.orEmpty()
      }.getOrElse { "" }
    android.util.Log.i("LanDrop", "folder simpan=$recorded")

    super.onCreate(savedInstanceState)

    if (
      Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU &&
        checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED
    ) {
      requestPermissions(arrayOf(Manifest.permission.POST_NOTIFICATIONS), REQ_NOTIF)
    }
    runCatching {
      val intent = Intent(this, LandropService::class.java)
      if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) startForegroundService(intent)
      else startService(intent)
    }.onFailure { android.util.Log.w("LanDrop", "service gagal: $it") }

    // Android 15 memaksa edge-to-edge untuk targetSdk 35+, jadi UI tetap
    // menggambar di bawah status bar kalau tidak diberi inset. Padding pada
    // root view menggeser seluruh WebView ke bawah status bar dan di atas
    // navigation bar — UI di public/ tidak perlu diubah.
    val root = findViewById<android.view.View>(android.R.id.content)
    ViewCompat.setOnApplyWindowInsetsListener(root) { view, insets ->
      val bars =
        insets.getInsets(
          WindowInsetsCompat.Type.systemBars() or WindowInsetsCompat.Type.displayCutout()
        )
      view.setPadding(bars.left, bars.top, bars.right, bars.bottom)
      insets
    }
    ViewCompat.requestApplyInsets(root)

    // Discovery memakai UDP broadcast ke port 41234. Tanpa lock ini Android
    // membuang paket broadcast begitu layar mati atau Wi-Fi masuk mode hemat
    // daya, jadi perangkat lain tidak pernah melihat HP ini.
    val wifi = applicationContext.getSystemService(Context.WIFI_SERVICE) as? WifiManager
    multicastLock =
      wifi?.createMulticastLock("landrop-discovery")?.apply {
        setReferenceCounted(true)
        runCatching { acquire() }
          .onFailure { android.util.Log.w("LanDrop", "multicast lock gagal: $it") }
      }

    ensureStoragePermission()
  }

  /**
   * Android 9 ke bawah belum punya RELATIVE_PATH, jadi berkas harus ditulis
   * langsung ke folder publik (Pictures/Movies/Music) supaya masuk Galeri —
   * dan itu menuntut WRITE_EXTERNAL_STORAGE. Izin diminta sekali; setelah
   * diberikan berlaku sampai aplikasi dihapus. Android 10 ke atas lewat
   * MediaStore dan tidak perlu izin sama sekali.
   */
  private fun ensureStoragePermission() {
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) return
    if (hasStoragePermission()) return
    requestPermissions(arrayOf(Manifest.permission.WRITE_EXTERNAL_STORAGE), REQ_STORAGE)
  }

  private fun hasStoragePermission(): Boolean =
    checkSelfPermission(Manifest.permission.WRITE_EXTERNAL_STORAGE) == PackageManager.PERMISSION_GRANTED

  override fun onRequestPermissionsResult(
    requestCode: Int,
    permissions: Array<out String>,
    grantResults: IntArray
  ) {
    super.onRequestPermissionsResult(requestCode, permissions, grantResults)
    if (requestCode == REQ_NOTIF) return
    if (requestCode != REQ_STORAGE) return
    if (grantResults.firstOrNull() == PackageManager.PERMISSION_GRANTED) return
    explainStoragePermission()
  }

  private fun explainStoragePermission() {
    val canAskAgain =
      shouldShowRequestPermissionRationale(Manifest.permission.WRITE_EXTERNAL_STORAGE)
    android.app.AlertDialog
      .Builder(this)
      .setTitle("Izin penyimpanan diperlukan")
      .setMessage(
        "LAN DROP menyimpan berkas yang diterima ke Galeri dan file manager. " +
          "Di versi Android ini izin penyimpanan wajib diberikan; cukup sekali dan berlaku " +
          "sampai aplikasi dihapus."
      )
      .setCancelable(false)
      .setPositiveButton(if (canAskAgain) "Beri izin" else "Buka pengaturan") { _, _ ->
        if (canAskAgain) {
          requestPermissions(arrayOf(Manifest.permission.WRITE_EXTERNAL_STORAGE), REQ_STORAGE)
        } else {
          startActivity(
            Intent(
              Settings.ACTION_APPLICATION_DETAILS_SETTINGS,
              Uri.fromParts("package", packageName, null)
            )
          )
        }
      }
      .setNegativeButton("Keluar") { _, _ -> finish() }
      .show()
  }

  override fun onDestroy() {
    runCatching { multicastLock?.release() }
    multicastLock = null
    super.onDestroy()
  }

  companion object {
    const val SAVE_DIR_MARKER = "landrop-save-dir"
    private const val REQ_STORAGE = 5001
    private const val REQ_NOTIF = 5002
  }
}
