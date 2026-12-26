package id.hanxthvy.landrop

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.Service
import android.content.Intent
import android.os.Build
import android.os.IBinder
import androidx.core.app.NotificationCompat

class LandropService : Service() {
  override fun onBind(intent: Intent?): IBinder? = null

  override fun onCreate() {
    super.onCreate()
    val nm = getSystemService(NotificationManager::class.java)
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
      val channel = NotificationChannel(CHANNEL, "LAN DROP aktif", NotificationManager.IMPORTANCE_LOW)
      channel.setShowBadge(false)
      nm?.createNotificationChannel(channel)
    }
    val notif: Notification =
      NotificationCompat.Builder(this, CHANNEL)
        .setSmallIcon(android.R.drawable.stat_notify_sync)
        .setContentTitle("LAN DROP aktif")
        .setContentText("Menunggu kiriman dari perangkat lain")
        .setOngoing(true)
        .setPriority(NotificationCompat.PRIORITY_LOW)
        .build()
    startForeground(NOTIF_ID, notif)
  }

  override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int = START_STICKY

  companion object {
    private const val CHANNEL = "landrop-aktif"
    private const val NOTIF_ID = 1
  }
}
