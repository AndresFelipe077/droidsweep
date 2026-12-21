package io.github.andresfelipe077.droidsweep.boot

import android.Manifest
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.os.Build
import androidx.core.app.NotificationCompat
import androidx.core.app.NotificationManagerCompat
import androidx.core.content.ContextCompat
import io.github.andresfelipe077.droidsweep.MainActivity
import io.github.andresfelipe077.droidsweep.R
import io.github.andresfelipe077.droidsweep.shizuku.ShizukuConnection
import rikka.shizuku.Shizuku

/**
 * After a reboot Shizuku is stopped (unless it was started with root), so droidsweep
 * cannot work. Remind the user with a notification that opens the setup guide.
 */
class BootReceiver : BroadcastReceiver() {

    override fun onReceive(context: Context, intent: Intent) {
        if (intent.action != Intent.ACTION_BOOT_COMPLETED) return
        if (Shizuku.pingBinder() || !isShizukuInstalled(context)) return
        showShizukuStoppedNotification(context)
    }

    private fun isShizukuInstalled(context: Context) =
        context.packageManager.getLaunchIntentForPackage(ShizukuConnection.SHIZUKU_PACKAGE) != null

    companion object {
        private const val CHANNEL_ID = "shizuku_status"
        private const val NOTIFICATION_ID = 1

        fun showShizukuStoppedNotification(context: Context) {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU &&
                ContextCompat.checkSelfPermission(context, Manifest.permission.POST_NOTIFICATIONS) !=
                PackageManager.PERMISSION_GRANTED
            ) {
                return
            }
            val manager = context.getSystemService(NotificationManager::class.java)
            manager.createNotificationChannel(
                NotificationChannel(
                    CHANNEL_ID,
                    context.getString(R.string.channel_shizuku),
                    NotificationManager.IMPORTANCE_DEFAULT,
                ),
            )
            val open = PendingIntent.getActivity(
                context,
                0,
                Intent(context, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK),
                PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
            )
            val notification = NotificationCompat.Builder(context, CHANNEL_ID)
                .setSmallIcon(R.drawable.ic_notification)
                .setContentTitle(context.getString(R.string.notif_shizuku_title))
                .setContentText(context.getString(R.string.notif_shizuku_text))
                .setStyle(NotificationCompat.BigTextStyle().bigText(context.getString(R.string.notif_shizuku_text)))
                .setContentIntent(open)
                .setAutoCancel(true)
                .build()
            NotificationManagerCompat.from(context).notify(NOTIFICATION_ID, notification)
        }
    }
}
