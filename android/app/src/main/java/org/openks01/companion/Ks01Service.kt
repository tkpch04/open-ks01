// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026-2027 Timothy Kenneth (tkpch04)
package org.openks01.companion

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.content.pm.ServiceInfo
import android.database.ContentObserver
import android.hardware.usb.UsbManager
import android.media.AudioManager
import android.os.Build
import android.os.Handler
import android.os.IBinder
import android.os.Looper
import android.provider.Settings
import androidx.core.app.NotificationCompat
import java.util.concurrent.Executors
import kotlin.math.roundToInt

class Ks01Service : Service() {
    companion object {
        const val CHANNEL_ID = "openks01_control"
        const val NOTIF_ID = 1052

        const val ACT_VOL_DN = "org.openks01.companion.ACT_VOL_DN"
        const val ACT_VOL_UP = "org.openks01.companion.ACT_VOL_UP"
        const val ACT_NEXT_SLOT = "org.openks01.companion.ACT_NEXT_SLOT"
        const val ACT_MUTE = "org.openks01.companion.ACT_MUTE"

        val usbExec = Executors.newSingleThreadExecutor()
        @Volatile var latestStatus: DeviceStatus? = null
            private set
        @Volatile var statusListener: ((DeviceStatus?) -> Unit)? = null
        @Volatile private var runningInstance: Ks01Service? = null

        private val slotNames = arrayOf("Flat Ref", "Warm Harman", "Vocal Detail", "User Custom")

        fun start(context: Context) {
            val i = Intent(context.applicationContext, Ks01Service::class.java)
            try {
                if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
                    context.applicationContext.startForegroundService(i)
                } else {
                    context.applicationContext.startService(i)
                }
            } catch (_: Exception) {
            }
        }

        fun refreshNotification() {
            runningInstance?.updateNotification()
        }

        fun syncPhoneVolumeFromApp(context: Context, pct: Int, muted: Boolean) {
            try {
                val am = context.getSystemService(Context.AUDIO_SERVICE) as AudioManager
                val max = am.getStreamMaxVolume(AudioManager.STREAM_MUSIC).coerceAtLeast(1)
                val target = if (muted) 0 else (pct * max / 100f).roundToInt().coerceIn(0, max)
                runningInstance?.recordOsVol(pct, muted)
                am.setStreamVolume(AudioManager.STREAM_MUSIC, target, 0)
            } catch (_: Exception) {
            }
        }
    }

    private val mainHandler = Handler(Looper.getMainLooper())
    private lateinit var hid: Ks01UsbHid
    private lateinit var nm: NotificationManager
    private lateinit var am: AudioManager
    @Volatile private var wasConnected = false
    @Volatile private var lastNotifKey = ""
    @Volatile private var lastTempNotifMs = 0L
    @Volatile private var lastOsPct = -1
    @Volatile private var lastOsMuted = false

    fun recordOsVol(pct: Int, muted: Boolean) {
        lastOsPct = pct
        lastOsMuted = muted
    }

    private fun handleOsVolumeChanged() {
        val st = latestStatus ?: return
        if ((st.volMode and 0x01) != 0 || !hid.isConnected) return
        val max = am.getStreamMaxVolume(AudioManager.STREAM_MUSIC).coerceAtLeast(1)
        val cur = am.getStreamVolume(AudioManager.STREAM_MUSIC)
        val muted = cur == 0 || (Build.VERSION.SDK_INT >= Build.VERSION_CODES.M && am.isStreamMute(AudioManager.STREAM_MUSIC))
        val pct = if (muted) 0 else (cur * 100f / max).roundToInt().coerceIn(0, st.maxVolPct)
        if (pct == lastOsPct && muted == lastOsMuted) return
        lastOsPct = pct
        lastOsMuted = muted
        usbExec.execute {
            if (!hid.isConnected) return@execute
            hid.setHwVolume(pct, if (muted) 1 else 0)
            val updated = hid.getStatus()
            if (updated != null) {
                latestStatus = updated
                mainHandler.post {
                    statusListener?.invoke(updated)
                    updateNotification()
                }
            }
        }
    }

    private val volReceiver = object : BroadcastReceiver() {
        override fun onReceive(context: Context, intent: Intent) {
            val stream = intent.getIntExtra("android.media.EXTRA_VOLUME_STREAM_TYPE", -1)
            if (stream == -1 || stream == AudioManager.STREAM_MUSIC) {
                handleOsVolumeChanged()
            }
        }
    }

    private val volObserver = object : ContentObserver(mainHandler) {
        override fun onChange(selfChange: Boolean) {
            handleOsVolumeChanged()
        }
    }

    private val detachReceiver = object : BroadcastReceiver() {
        override fun onReceive(context: Context, intent: Intent) {
            if (intent.action == UsbManager.ACTION_USB_DEVICE_DETACHED) {
                if (hid.findDevice() == null) {
                    hid.disconnect()
                    wasConnected = false
                    MediaBridgeService.resetSentCache()
                    latestStatus = null
                    statusListener?.invoke(null)
                    stopSelf()
                }
            }
        }
    }

    private val pollTask = object : Runnable {
        override fun run() {
            usbExec.execute {
                if (!hid.isConnected) {
                    hid.tryConnect(requestPermissionIfNeeded = false)
                }
                if (hid.isConnected) {
                    if (!wasConnected) {
                        wasConnected = true
                        MediaBridgeService.resyncNow(applicationContext, force = true)
                    } else {
                        MediaBridgeService.resyncNow(applicationContext, force = false)
                    }
                    val st = hid.getStatus()
                    if (st != null) {
                        val wasNull = latestStatus == null
                        latestStatus = st
                        if (wasNull) {
                            val max = am.getStreamMaxVolume(AudioManager.STREAM_MUSIC).coerceAtLeast(1)
                            val cur = am.getStreamVolume(AudioManager.STREAM_MUSIC)
                            lastOsMuted = cur == 0
                            lastOsPct = (cur * 100f / max).roundToInt().coerceIn(0, st.maxVolPct)
                        }
                        mainHandler.post {
                            statusListener?.invoke(st)
                            updateNotification()
                        }
                    }
                } else if (hid.findDevice() == null) {
                    wasConnected = false
                    MediaBridgeService.resetSentCache()
                    latestStatus = null
                    mainHandler.post {
                        statusListener?.invoke(null)
                        stopSelf()
                    }
                    return@execute
                }
            }
            mainHandler.postDelayed(this, 2000L)
        }
    }

    override fun onCreate() {
        super.onCreate()
        runningInstance = this
        hid = Ks01UsbHid.shared(this)
        nm = getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager
        am = getSystemService(Context.AUDIO_SERVICE) as AudioManager
        ensureChannel()

        val f = IntentFilter(UsbManager.ACTION_USB_DEVICE_DETACHED)
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            registerReceiver(detachReceiver, f, RECEIVER_NOT_EXPORTED)
        } else {
            registerReceiver(detachReceiver, f)
        }
        val vf = IntentFilter("android.media.VOLUME_CHANGED_ACTION")
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            registerReceiver(volReceiver, vf, RECEIVER_EXPORTED)
        } else {
            registerReceiver(volReceiver, vf)
        }
        contentResolver.registerContentObserver(Settings.System.CONTENT_URI, true, volObserver)

        val notif = buildNotification()
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE) {
            startForeground(NOTIF_ID, notif, ServiceInfo.FOREGROUND_SERVICE_TYPE_CONNECTED_DEVICE)
        } else {
            startForeground(NOTIF_ID, notif)
        }
        mainHandler.post(pollTask)
    }

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        when (intent?.action) {
            ACT_VOL_DN -> stepHwVol(-4)
            ACT_VOL_UP -> stepHwVol(+4)
            ACT_NEXT_SLOT -> cycleSlot()
            ACT_MUTE -> toggleMute()
            else -> updateNotification()
        }
        return START_STICKY
    }

    override fun onDestroy() {
        super.onDestroy()
        runningInstance = null
        mainHandler.removeCallbacks(pollTask)
        try { unregisterReceiver(detachReceiver) } catch (_: Exception) {}
        try { unregisterReceiver(volReceiver) } catch (_: Exception) {}
        try { contentResolver.unregisterContentObserver(volObserver) } catch (_: Exception) {}
    }

    override fun onBind(intent: Intent?): IBinder? = null

    private fun stepHwVol(delta: Int) {
        usbExec.execute {
            if (!hid.isConnected) hid.tryConnect(false)
            val st = hid.getStatus() ?: latestStatus ?: return@execute
            val next = (st.volPct + delta).coerceIn(0, st.maxVolPct)
            hid.setHwVolume(next, 0)
            val updated = hid.getStatus()
            if (updated != null) {
                latestStatus = updated
                mainHandler.post {
                    statusListener?.invoke(updated)
                    updateNotification()
                }
            }
        }
    }

    private fun toggleMute() {
        usbExec.execute {
            if (!hid.isConnected) hid.tryConnect(false)
            val st = hid.getStatus() ?: latestStatus ?: return@execute
            hid.setHwVolume(st.volPct, if (st.isMuted) 0 else 1)
            val updated = hid.getStatus()
            if (updated != null) {
                latestStatus = updated
                mainHandler.post {
                    statusListener?.invoke(updated)
                    updateNotification()
                }
            }
        }
    }

    private fun cycleSlot() {
        usbExec.execute {
            if (!hid.isConnected) hid.tryConnect(false)
            val st = hid.getStatus() ?: latestStatus ?: return@execute
            val next = (st.activeSlot + 1) % 4
            hid.switchPresetSlot(next)
            val updated = hid.getStatus()
            if (updated != null) {
                latestStatus = updated
                mainHandler.post {
                    statusListener?.invoke(updated)
                    updateNotification()
                }
            }
        }
    }

    private fun ensureChannel() {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
            val ch = NotificationChannel(CHANNEL_ID, "OpenKS01 Hardware Control", NotificationManager.IMPORTANCE_LOW).apply {
                description = "Live DAC status and quick controls while OpenKS01 is connected"
                setShowBadge(false)
            }
            nm.createNotificationChannel(ch)
        }
    }

    private fun actIntent(action: String, reqCode: Int): PendingIntent {
        val i = Intent(this, Ks01Service::class.java).setAction(action)
        val flags = PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE
        return PendingIntent.getService(this, reqCode, i, flags)
    }

    private fun buildNotification(): Notification {
        val st = latestStatus
        val ext = MediaBridgeService.current
        val openApp = PendingIntent.getActivity(
            this, 0,
            Intent(this, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP),
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE
        )

        val title = if (st != null) {
            val mode = if (st.isDsd) "DSD" else "PCM"
            val rate = if (st.sampleRateHz >= 1000L) "%.1fk".format(st.sampleRateHz / 1000.0) else "${st.sampleRateHz}"
            val vol = if (st.isMuted) "MUTED" else "Vol ${st.volPct}%"
            val tmp = if (st.tempC > 0) "  |  ${st.tempC}\u00B0C" else ""
            "KS01  -  $mode $rate  |  $vol$tmp"
        } else {
            "OpenKS01 Active"
        }

        val slot = slotNames.getOrElse(st?.activeSlot ?: 0) { "Slot 1" }
        val track = if (ext != null && ext.isPlaying && ext.title.isNotBlank()) "  -  ${ext.oledString()}" else ""
        val text = "$slot$track"

        return NotificationCompat.Builder(this, CHANNEL_ID)
            .setSmallIcon(R.drawable.ic_launcher_foreground)
            .setContentTitle(title)
            .setContentText(text)
            .setContentIntent(openApp)
            .setOngoing(true)
            .setSilent(true)
            .setOnlyAlertOnce(true)
            .setShowWhen(false)
            .setSortKey("z_openks01")
            .setPriority(NotificationCompat.PRIORITY_LOW)
            .addAction(0, "Vol -", actIntent(ACT_VOL_DN, 1))
            .addAction(0, "Vol +", actIntent(ACT_VOL_UP, 2))
            .addAction(0, "Preset", actIntent(ACT_NEXT_SLOT, 3))
            .addAction(0, if (st?.isMuted == true) "Unmute" else "Mute", actIntent(ACT_MUTE, 4))
            .build()
    }

    fun updateNotification() {
        try {
            val st = latestStatus
            val ext = MediaBridgeService.current
            val baseKey = "${st?.isDsd}|${st?.sampleRateHz}|${st?.volPct}|${st?.isMuted}|${st?.activeSlot}|${ext?.isPlaying}|${ext?.oledString()}"
            val fullKey = "$baseKey|${st?.tempC}"
            if (fullKey == lastNotifKey) return
            val now = android.os.SystemClock.elapsedRealtime()
            val prevBase = lastNotifKey.substringBeforeLast('|')
            if (baseKey == prevBase && now - lastTempNotifMs < 15_000L) return
            lastNotifKey = fullKey
            lastTempNotifMs = now
            nm.notify(NOTIF_ID, buildNotification())
        } catch (_: Exception) {
        }
    }
}
