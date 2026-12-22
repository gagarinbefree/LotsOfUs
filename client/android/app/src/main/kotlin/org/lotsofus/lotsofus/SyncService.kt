package org.lotsofus.lotsofus

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Intent
import android.os.Build
import android.os.IBinder

/** Keep an already running in-process network session eligible for background sync. */
class SyncService : Service() {
    /** Process-local status. No endpoint, message, token or account crosses this boundary. */
    companion object {
        private const val STATUS = 41
        private const val ACTIVITY = 42
        private const val SYNC = "peer_sync"
        private const val MESSAGES = "private_activity"
        var current: SyncService? = null
            private set
    }

    /** Create channels before promotion. Report only fixed, private notification text. */
    override fun onCreate() {
        super.onCreate()
        val manager = getSystemService(NotificationManager::class.java)
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
            manager.createNotificationChannel(NotificationChannel(SYNC, "Background sync", NotificationManager.IMPORTANCE_LOW))
            manager.createNotificationChannel(NotificationChannel(MESSAGES, "Message activity", NotificationManager.IMPORTANCE_DEFAULT))
        }
        try {
            startForeground(STATUS, notice(true))
            current = this
        } catch (_: RuntimeException) {
            stopSelf()
        }
    }

    /** Build the persistent status for [sync] or a generic activity notice without sender data. */
    @Suppress("DEPRECATION")
    private fun notice(sync: Boolean): Notification {
        val intent = Intent(this, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP)
        val tap = PendingIntent.getActivity(this, 0, intent, PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT)
        val builder = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
            Notification.Builder(this, if (sync) SYNC else MESSAGES)
        } else {
            Notification.Builder(this)
        }
        return builder.setSmallIcon(android.R.drawable.stat_notify_chat)
            .setContentTitle("LotsOfUs")
            .setContentText(if (sync) "Background sync is active" else "New message activity")
            .setContentIntent(tap)
            .setOngoing(sync)
            .setAutoCancel(!sync)
            .setVisibility(Notification.VISIBILITY_SECRET)
            .build()
    }

    /** Clear the transient activity alert on resume while preserving the service indicator. */
    fun dismissActivity() {
        getSystemService(NotificationManager::class.java).cancel(ACTIVITY)
    }

    /** Replace the single activity notification. Return false after permission revocation. */
    fun alert(): Boolean {
        val manager = getSystemService(NotificationManager::class.java)
        if (!manager.areNotificationsEnabled()) return false
        manager.notify(ACTIVITY, notice(false))
        return true
    }

    /** Ignore [intent], [flags] and [startId]. Never restart after process death. */
    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int = START_NOT_STICKY

    /** Do not expose a binder for [intent]. Return null for every caller. */
    override fun onBind(intent: Intent?): IBinder? = null

    /** Stop promptly when Android exhausts the quota for [startId] and [fgsType]. */
    override fun onTimeout(startId: Int, fgsType: Int) {
        stopSelf()
    }

    /** Release the service and remove private notifications on stop and task removal. */
    override fun onDestroy() {
        current = null
        dismissActivity()
        stopForeground(STOP_FOREGROUND_REMOVE)
        super.onDestroy()
    }
}
