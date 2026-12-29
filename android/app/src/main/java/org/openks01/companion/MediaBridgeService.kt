package org.openks01.companion

import android.content.ComponentName
import android.content.Context
import android.media.MediaMetadata
import android.media.session.MediaController
import android.media.session.MediaSessionManager
import android.media.session.PlaybackState
import android.provider.Settings
import android.service.notification.NotificationListenerService
import java.util.concurrent.Executors

data class ExternalMediaState(
    val packageName: String,
    val appLabel: String,
    val title: String,
    val artist: String,
    val isPlaying: Boolean
) {
    fun oledString(): String {
        val a = artist.trim()
        val t = title.trim()
        return if (a.isNotEmpty()) "$t - $a" else t
    }
}

class MediaBridgeService : NotificationListenerService() {
    companion object {
        private val preferredPkgs = setOf(
            "com.maxmpz.audioplayer",
            "com.apple.android.music",
            "com.hiby.music",
            "com.extreamsd.usbaudioplayerpro",
            "com.spotify.music",
            "com.google.android.apps.youtube.music"
        )

        @Volatile var current: ExternalMediaState? = null
            private set
        @Volatile private var activeController: MediaController? = null
        @Volatile var listener: ((ExternalMediaState?) -> Unit)? = null
        @Volatile private var lastOledSent: String = ""
        private val usbExec = Executors.newSingleThreadExecutor()

        fun isEnabled(context: Context): Boolean {
            val flat = Settings.Secure.getString(context.contentResolver, "enabled_notification_listeners") ?: return false
            return flat.contains(context.packageName)
        }

        fun pushCurrentToOled(context: Context, force: Boolean = false) {
            val st = current
            val text = if (st != null && st.isPlaying) st.oledString() else ""
            if (!force && text == lastOledSent) return
            Ks01Service.usbExec.execute {
                val hid = Ks01UsbHid.shared(context)
                if (!hid.isConnected) hid.tryConnect(requestPermissionIfNeeded = false)
                if (hid.isConnected && hid.setNowPlaying(text)) {
                    lastOledSent = text
                }
            }
            Ks01Service.refreshNotification()
        }

        fun playPause() {
            val c = activeController ?: return
            val playing = c.playbackState?.state == PlaybackState.STATE_PLAYING
            if (playing) c.transportControls.pause() else c.transportControls.play()
        }

        fun next() { activeController?.transportControls?.skipToNext() }
        fun prev() { activeController?.transportControls?.skipToPrevious() }
    }

    private var sessionManager: MediaSessionManager? = null
    private var attachedController: MediaController? = null

    private val controllerCb = object : MediaController.Callback() {
        override fun onMetadataChanged(metadata: MediaMetadata?) { publish() }
        override fun onPlaybackStateChanged(state: PlaybackState?) { publish() }
    }

    private val sessionsListener = MediaSessionManager.OnActiveSessionsChangedListener { controllers ->
        pickController(controllers ?: emptyList())
    }

    override fun onListenerConnected() {
        super.onListenerConnected()
        val sm = getSystemService(Context.MEDIA_SESSION_SERVICE) as MediaSessionManager
        sessionManager = sm
        val cn = ComponentName(this, MediaBridgeService::class.java)
        try {
            sm.addOnActiveSessionsChangedListener(sessionsListener, cn)
            pickController(sm.getActiveSessions(cn))
        } catch (_: SecurityException) {
        }
    }

    override fun onListenerDisconnected() {
        super.onListenerDisconnected()
        try { sessionManager?.removeOnActiveSessionsChangedListener(sessionsListener) } catch (_: Exception) {}
        detachController()
        current = null
        listener?.invoke(null)
    }

    private fun detachController() {
        try { attachedController?.unregisterCallback(controllerCb) } catch (_: Exception) {}
        attachedController = null
        activeController = null
    }

    private fun pickController(list: List<MediaController>) {
        val external = list.filter { it.packageName != packageName }
        val chosen = external.firstOrNull {
            it.playbackState?.state == PlaybackState.STATE_PLAYING && it.packageName in preferredPkgs
        } ?: external.firstOrNull {
            it.playbackState?.state == PlaybackState.STATE_PLAYING
        } ?: external.firstOrNull {
            it.packageName in preferredPkgs
        } ?: external.firstOrNull()

        if (chosen?.sessionToken != attachedController?.sessionToken) {
            detachController()
            attachedController = chosen
            activeController = chosen
            chosen?.registerCallback(controllerCb)
        }
        publish()
    }

    private fun publish() {
        val c = attachedController
        if (c == null) {
            current = null
            listener?.invoke(null)
            return
        }
        val md = c.metadata
        val title = md?.getString(MediaMetadata.METADATA_KEY_TITLE) ?: ""
        val artist = md?.getString(MediaMetadata.METADATA_KEY_ARTIST) ?: ""
        val playing = c.playbackState?.state == PlaybackState.STATE_PLAYING
        val label = when (c.packageName) {
            "com.maxmpz.audioplayer" -> "Poweramp"
            "com.apple.android.music" -> "Apple Music"
            "com.spotify.music" -> "Spotify"
            "com.google.android.apps.youtube.music" -> "YT Music"
            "com.hiby.music" -> "HiBy Music"
            "com.extreamsd.usbaudioplayerpro" -> "UAPP"
            else -> c.packageName.substringAfterLast('.')
        }
        val st = ExternalMediaState(c.packageName, label, title, artist, playing)
        current = st
        listener?.invoke(st)
        // Push directly from background service so OLED updates even when MainActivity is minimized!
        pushCurrentToOled(applicationContext)
    }
}
