// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026-2027 Timothy Kenneth (tkpch04)
package org.openks01.companion

import android.content.ComponentName
import android.content.Context
import android.media.MediaMetadata
import android.media.session.MediaController
import android.media.session.MediaSessionManager
import android.media.session.PlaybackState
import android.provider.Settings
import android.service.notification.NotificationListenerService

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
        private const val PREFS_NAME = "openks01_prefs"
        private const val KEY_SHOW_TITLE = "show_title"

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
        @Volatile private var connectedInstance: MediaBridgeService? = null

        fun isEnabled(context: Context): Boolean {
            val flat = Settings.Secure.getString(context.contentResolver, "enabled_notification_listeners") ?: return false
            return flat.contains(context.packageName)
        }

        fun isShowTitleEnabled(context: Context): Boolean {
            return context.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)
                .getBoolean(KEY_SHOW_TITLE, true)
        }

        fun setShowTitleEnabled(context: Context, enabled: Boolean) {
            context.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)
                .edit()
                .putBoolean(KEY_SHOW_TITLE, enabled)
                .apply()
            if (enabled) {
                resyncNow(context, force = true)
            } else {
                sendTextToOled(context, "", force = true)
            }
        }

        fun resetSentCache() {
            lastOledSent = ""
        }

        private fun isActiveState(state: Int?): Boolean {
            return state == PlaybackState.STATE_PLAYING || state == PlaybackState.STATE_BUFFERING
        }

        private fun chooseController(list: List<MediaController>, selfPkg: String): MediaController? {
            val external = list.filter { it.packageName != selfPkg }
            return external.firstOrNull {
                isActiveState(it.playbackState?.state) && it.packageName in preferredPkgs
            } ?: external.firstOrNull {
                isActiveState(it.playbackState?.state)
            } ?: external.firstOrNull {
                it.packageName in preferredPkgs && !it.metadata?.getString(MediaMetadata.METADATA_KEY_TITLE).isNullOrBlank()
            } ?: external.firstOrNull {
                !it.metadata?.getString(MediaMetadata.METADATA_KEY_TITLE).isNullOrBlank()
            } ?: external.firstOrNull()
        }

        private fun toMediaState(c: MediaController): ExternalMediaState {
            val md = c.metadata
            val title = md?.getString(MediaMetadata.METADATA_KEY_TITLE) ?: ""
            val artist = md?.getString(MediaMetadata.METADATA_KEY_ARTIST)
                ?: md?.getString(MediaMetadata.METADATA_KEY_ALBUM_ARTIST)
                ?: ""
            val playing = isActiveState(c.playbackState?.state)
            val label = when (c.packageName) {
                "com.maxmpz.audioplayer" -> "Poweramp"
                "com.apple.android.music" -> "Apple Music"
                "com.spotify.music" -> "Spotify"
                "com.google.android.apps.youtube.music" -> "YT Music"
                "com.hiby.music" -> "HiBy Music"
                "com.extreamsd.usbaudioplayerpro" -> "UAPP"
                else -> c.packageName.substringAfterLast('.')
            }
            return ExternalMediaState(c.packageName, label, title, artist, playing)
        }

        private fun sendTextToOled(context: Context, text: String, force: Boolean) {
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

        fun resyncNow(context: Context, force: Boolean = true): String? {
            if (!isShowTitleEnabled(context)) {
                sendTextToOled(context, "", force = force)
                return null
            }
            if (!isEnabled(context)) return null

            val appCtx = context.applicationContext
            val cn = ComponentName(appCtx, MediaBridgeService::class.java)
            if (connectedInstance == null) {
                try {
                    requestRebind(cn)
                } catch (_: Exception) {
                }
            }
            try {
                val sm = appCtx.getSystemService(Context.MEDIA_SESSION_SERVICE) as MediaSessionManager
                val list = sm.getActiveSessions(cn)
                val chosen = chooseController(list, appCtx.packageName)
                if (chosen != null) {
                    activeController = chosen
                    val st = toMediaState(chosen)
                    current = st
                    listener?.invoke(st)
                    val text = if (st.title.isNotBlank() && (st.isPlaying || force)) st.oledString() else ""
                    sendTextToOled(appCtx, text, force = force)
                    return text.ifBlank { null }
                } else {
                    current = null
                    listener?.invoke(null)
                    sendTextToOled(appCtx, "", force = force)
                    return null
                }
            } catch (_: SecurityException) {
                pushCurrentToOled(appCtx, force = force)
                return current?.oledString()?.ifBlank { null }
            }
        }

        fun pushCurrentToOled(context: Context, force: Boolean = false) {
            if (!isShowTitleEnabled(context)) {
                sendTextToOled(context, "", force = force)
                return
            }
            val st = current
            val text = if (st != null && st.title.isNotBlank() && (st.isPlaying || force)) st.oledString() else ""
            sendTextToOled(context, text, force = force)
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
    private val attachedControllers = mutableMapOf<String, MediaController>()

    private val controllerCb = object : MediaController.Callback() {
        override fun onMetadataChanged(metadata: MediaMetadata?) { refreshFromSessions() }
        override fun onPlaybackStateChanged(state: PlaybackState?) { refreshFromSessions() }
    }

    private val sessionsListener = MediaSessionManager.OnActiveSessionsChangedListener { controllers ->
        syncControllers(controllers ?: emptyList())
    }

    override fun onListenerConnected() {
        super.onListenerConnected()
        connectedInstance = this
        val sm = getSystemService(Context.MEDIA_SESSION_SERVICE) as MediaSessionManager
        sessionManager = sm
        val cn = ComponentName(this, MediaBridgeService::class.java)
        try {
            sm.addOnActiveSessionsChangedListener(sessionsListener, cn)
            syncControllers(sm.getActiveSessions(cn))
        } catch (_: SecurityException) {
        }
    }

    override fun onListenerDisconnected() {
        super.onListenerDisconnected()
        if (connectedInstance === this) connectedInstance = null
        try { sessionManager?.removeOnActiveSessionsChangedListener(sessionsListener) } catch (_: Exception) {}
        detachAllControllers()
        current = null
        listener?.invoke(null)
    }

    private fun detachAllControllers() {
        attachedControllers.values.forEach {
            try { it.unregisterCallback(controllerCb) } catch (_: Exception) {}
        }
        attachedControllers.clear()
        activeController = null
    }

    private fun refreshFromSessions() {
        val sm = sessionManager
        if (sm != null) {
            try {
                syncControllers(sm.getActiveSessions(ComponentName(this, MediaBridgeService::class.java)))
                return
            } catch (_: SecurityException) {
            }
        }
        publish(activeController)
    }

    private fun syncControllers(list: List<MediaController>) {
        val external = list.filter { it.packageName != packageName }
        val keepTokens = external.map { it.sessionToken.toString() }.toSet()
        val it = attachedControllers.entries.iterator()
        while (it.hasNext()) {
            val e = it.next()
            if (e.key !in keepTokens) {
                try { e.value.unregisterCallback(controllerCb) } catch (_: Exception) {}
                it.remove()
            }
        }
        external.forEach { c ->
            val key = c.sessionToken.toString()
            if (key !in attachedControllers) {
                try {
                    c.registerCallback(controllerCb)
                    attachedControllers[key] = c
                } catch (_: Exception) {}
            }
        }
        val chosen = chooseController(list, packageName)
        activeController = chosen
        publish(chosen)
    }

    private fun publish(c: MediaController?) {
        if (c == null) {
            current = null
            listener?.invoke(null)
            if (isShowTitleEnabled(applicationContext)) {
                sendTextToOled(applicationContext, "", force = false)
            }
            return
        }
        val st = toMediaState(c)
        current = st
        listener?.invoke(st)
        pushCurrentToOled(applicationContext, force = false)
    }
}
