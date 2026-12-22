package org.lotsofus.lotsofus

import android.Manifest
import android.app.NotificationManager
import android.content.Intent
import android.content.pm.PackageManager
import android.net.wifi.WifiManager
import android.os.Build
import android.os.Bundle
import android.view.WindowManager
import io.crates.keyring.Keyring
import io.flutter.embedding.android.FlutterActivity
import io.flutter.embedding.engine.FlutterEngine
import io.flutter.plugin.common.MethodChannel

/** Protect account setup and expose only local service controls to Flutter. */
class MainActivity : FlutterActivity() {
    /** Activity-local multicast reception for an active discovery listener. */
    private var multicast: WifiManager.MulticastLock? = null

    /** Acquire or release reception according to [enabled]. Return false if Wi-Fi controls are unavailable. */
    private fun multicastEnabled(enabled: Boolean): Boolean {
        return try {
            if (enabled && multicast == null) {
                val wifi = applicationContext.getSystemService(WifiManager::class.java) ?: return false
                val lock = wifi.createMulticastLock("LotsOfUs.discovery")
                lock.setReferenceCounted(false)
                lock.acquire()
                multicast = lock
            } else if (!enabled) {
                multicast?.release()
                multicast = null
            }
            true
        } catch (_: RuntimeException) {
            false
        }
    }

    private var waiting: MethodChannel.Result? = null

    /** Restrict capture before Flutter draws, then initialize with [savedInstanceState]. */
    override fun onCreate(savedInstanceState: Bundle?) {
        window.addFlags(WindowManager.LayoutParams.FLAG_SECURE)
        Keyring.initializeNdkContext(applicationContext)
        super.onCreate(savedInstanceState)
    }

    /** Register privacy-preserving background controls on [flutterEngine]. */
    override fun configureFlutterEngine(flutterEngine: FlutterEngine) {
        super.configureFlutterEngine(flutterEngine)
        MethodChannel(flutterEngine.dartExecutor.binaryMessenger, "org.lotsofus/sync")
            .setMethodCallHandler { call, result ->
                when (call.method) {
                    "multicast" -> result.success(multicastEnabled(call.arguments == true))

                    "start" -> requestStart(result)
                    "active" -> result.success(SyncService.current != null &&
                        getSystemService(NotificationManager::class.java).areNotificationsEnabled())
                    "alert" -> result.success(SyncService.current?.alert() == true)
                    "stop" -> {
                        stopSync()
                        result.success(true)
                    }
                    else -> result.notImplemented()
                }
            }
    }

    /** Request permission only on explicit start. Complete [result] after a decision. */
    private fun requestStart(result: MethodChannel.Result) {
        if (waiting != null) {
            result.success(false)
        } else if (Build.VERSION.SDK_INT >= 33 &&
            checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED) {
            waiting = result
            requestPermissions(arrayOf(Manifest.permission.POST_NOTIFICATIONS), 7411)
        } else {
            result.success(startSync())
        }
    }

    /** Start while the activity is visible. Return false for denied or restricted starts. */
    private fun startSync(): Boolean {
        if (!getSystemService(NotificationManager::class.java).areNotificationsEnabled()) return false
        val intent = Intent(this, SyncService::class.java)
        return try {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) startForegroundService(intent)
            else startService(intent)
            true
        } catch (_: RuntimeException) {
            false
        }
    }

    /** Complete our [requestCode] with [grantResults] or forward other [permissions] to Flutter. */
    override fun onRequestPermissionsResult(requestCode: Int, permissions: Array<out String>, grantResults: IntArray) {
        if (requestCode != 7411) {
            super.onRequestPermissionsResult(requestCode, permissions, grantResults)
            return
        }
        val pending = waiting
        waiting = null
        pending?.success(grantResults.firstOrNull() == PackageManager.PERMISSION_GRANTED && startSync())
    }

    /** Cancel a pending start and stop the process-local service. */
    private fun stopSync() {
        waiting?.success(false)
        waiting = null
        stopService(Intent(this, SyncService::class.java))
    }

    /** Stop the service when the Flutter activity and its account session go away. */
    override fun onDestroy() {
        stopSync()
        multicastEnabled(false)
        super.onDestroy()
    }
}
