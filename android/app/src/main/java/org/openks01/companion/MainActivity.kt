// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026-2027 Timothy Kenneth (tkpch04)
package org.openks01.companion

import android.Manifest
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.content.pm.PackageManager
import android.content.res.ColorStateList
import android.graphics.Color
import android.graphics.Typeface
import android.graphics.drawable.GradientDrawable
import android.hardware.usb.UsbDevice
import android.hardware.usb.UsbManager
import android.os.Build
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.provider.Settings
import android.text.TextUtils
import android.view.Gravity
import android.view.HapticFeedbackConstants
import android.view.View
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.widget.HorizontalScrollView
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.SeekBar
import android.widget.TextView
import android.widget.Toast
import androidx.activity.result.contract.ActivityResultContracts
import androidx.appcompat.app.AppCompatActivity
import androidx.core.content.ContextCompat
import androidx.core.view.ViewCompat
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import kotlin.math.roundToInt

class MainActivity : AppCompatActivity() {
    internal lateinit var hid: Ks01UsbHid
    private val uiHandler = Handler(Looper.getMainLooper())
    internal val slots = PeqDefaults.defaultSlots()
    internal val shortSlotNames = arrayOf("FLAT", "WARM", "VOCAL", "USER", "BASS", "AIR", "STUDIO", "USER2")
    internal val chLabels = arrayOf("ST", "L", "R")

    internal var activeSlot = 0
    internal var selectedBand = 0
    internal var visibleBands = 10
    internal var peqEnabled = true
    internal var protectSlots = true
    internal var stereoWidthPct = 100
    internal var loudnessPct = 0
    internal var rateProfileEn = false
    internal val profFilter = intArrayOf(0, 1, 2)
    internal val profDpll = intArrayOf(5, 4, 3)
    internal var fwVersion = 0
    private var flashDirty = false
    internal var autoSaveFlash = false
    private val autoSaveRunnable = Runnable {
        if (autoSaveFlash && flashDirty && hid.isConnected) {
            Ks01Service.usbExec.execute { hid.saveToFlash() }
            flashDirty = false
            updateSaveStatus()
        }
    }

    internal var liveSampleRateHz = 48000L
    internal var liveIsDsd = false
    internal var liveTempC = 0
    internal var liveThermalFlags = 0
    internal var liveBitDepth = 32
    internal var liveStreaming: Boolean? = null
    internal var liveUnderruns: Long? = null
    internal var liveLevelValid = false
    internal var liveLevelDsd = false
    internal var livePeakL = 0f
    internal var livePeakR = 0f
    private var lastRxFrames: Long? = null
    internal var spLastWidth: Int? = null
    internal var spLastLoud: Int? = null
    internal var spLastXfeed: Int? = null
    internal var spSignature = ""

    internal var hwVolPct = 25
    internal var hwMuted = false
    private var draggingVol = false
    private var lastVolSendMs = 0L

    internal var dacFilter = 4
    internal var lastAutoTrimDb: Float? = null
    internal var dpllBw = 5
    internal var antiStandby = true
    internal var thdC2 = 0
    internal var thdC3 = 0
    internal var volMode = 1
    internal var maxVol = 100
    internal var startupVol = 25
    internal var softRamp = true
    internal var oledEnabled = true
    internal var oledMode = 0
    internal var oledTimeout = 15
    internal var oledBrightness = 128
    internal var oledFlip = false
    internal var oledMarquee = 2
    internal val btnMap = intArrayOf(1, 4, 6, 2, 5, 3, 9, 10)

    private lateinit var statusDot: View
    private lateinit var statusLineTv: TextView
    private lateinit var saveStatusTv: TextView
    private lateinit var onboardRow: LinearLayout
    private lateinit var volSeek: SeekBar
    private lateinit var volPctTv: TextView
    private lateinit var muteBtn: TextView
    private lateinit var tabBar: LinearLayout
    internal lateinit var tabContent: LinearLayout

    internal var eqView: EqCurveView? = null
    internal var gainKnob: RotaryKnobView? = null
    internal var freqKnob: RotaryKnobView? = null
    internal var qKnob: RotaryKnobView? = null
    internal var bandChipScroll: HorizontalScrollView? = null
    internal var bandHeaderTv: TextView? = null
    internal var filterTypePillTv: TextView? = null
    internal var chPillTv: TextView? = null
    internal var preampCell: ScrubValueCell? = null
    internal var balanceCell: ScrubValueCell? = null
    internal var slotTabViews: Array<TextView?> = arrayOfNulls(PeqDefaults.NUM_SLOTS)
    internal var bandCellViews: Array<View?> = arrayOfNulls(PeqDefaults.NUM_BANDS)
    internal var oledTiles: Array<OledPreviewTile?> = arrayOfNulls(9)

    internal var currentTab = 0

    internal val filterNames = arrayOf(
        "Apodizing Fast",
        "Fast Linear",
        "Slow Linear",
        "Fast Min Phase",
        "Slow Min Phase (Warm)",
        "Corrected Min Fast",
        "Brick Wall"
    )
    private val filterShorts = arrayOf("APOD", "FLIN", "SLIN", "FMIN", "SMIN", "HYBR", "BRIK")
    internal val oledModes = arrayOf("Dashboard", "Stereo VU", "16-Band", "PEQ Curve", "Scope", "Minimal", "Custom Art", "Signal Path", "Widgets")
    internal val marqueeSpeeds = arrayOf("Static", "Very Slow", "Slow (Smooth)", "Normal", "Fast")
    internal val xfeedLabels = arrayOf("Off", "Low", "Med", "High")
    internal val volModeNames = arrayOf("Synced OS Volume", "Independent HW")
    internal val btnActions = arrayOf(
        "None", "Vol +", "Vol -", "Play/Pause", "Next Track", "Prev Track",
        "Cycle Preset", "Mute Toggle", "Toggle OLED", "Cycle OLED Mode",
        "Toggle PEQ", "Next Filter", "Flip OLED 180", "Toggle Vol Mode", "Open Menu"
    )

    private val reqNotifPerm = registerForActivityResult(ActivityResultContracts.RequestPermission()) { _ ->
        if (hid.isConnected) Ks01Service.start(this)
    }

    private val usbReceiver = object : BroadcastReceiver() {
        override fun onReceive(context: Context, intent: Intent) {
            when (intent.action) {
                Ks01UsbHid.ACTION_USB_PERMISSION -> {
                    val granted = intent.getBooleanExtra(UsbManager.EXTRA_PERMISSION_GRANTED, false)
                    if (granted) {
                        @Suppress("DEPRECATION")
                        val dev = intent.getParcelableExtra<UsbDevice>(UsbManager.EXTRA_DEVICE)
                        if (dev != null) {
                            Ks01Service.usbExec.execute {
                                hid.openDevice(dev)
                                uiHandler.post { updateHeaderLine() }
                                if (hid.isConnected) onConnectedSync()
                            }
                        }
                    } else {
                        updateHeaderLine("USB permission denied")
                    }
                }
                UsbManager.ACTION_USB_DEVICE_ATTACHED -> connectAsync(requestPermission = true)
                UsbManager.ACTION_USB_DEVICE_DETACHED -> {
                    if (hid.findDevice() == null) {
                        hid.disconnect()
                        MediaBridgeService.resetSentCache()
                        updateHeaderLine()
                    }
                }
            }
        }
    }

    override fun onSaveInstanceState(outState: Bundle) {
        super.onSaveInstanceState(outState)
        outState.putInt("current_tab", currentTab)
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        currentTab = savedInstanceState?.getInt("current_tab", 0)?.coerceIn(0, 3) ?: 0
        Palette.load(this)
        hid = Ks01UsbHid.shared(this)
        visibleBands = getSharedPreferences("openks01_prefs", Context.MODE_PRIVATE)
            .getInt("visible_bands", 10)
            .let { if (it in PeqDefaults.bandCountChoices) it else 10 }
        autoSaveFlash = getSharedPreferences("openks01_prefs", Context.MODE_PRIVATE)
            .getBoolean("auto_save_flash", false)

        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU &&
            ContextCompat.checkSelfPermission(this, Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED
        ) {
            reqNotifPerm.launch(Manifest.permission.POST_NOTIFICATIONS)
        }

        val f = IntentFilter().apply {
            addAction(Ks01UsbHid.ACTION_USB_PERMISSION)
            addAction(UsbManager.ACTION_USB_DEVICE_ATTACHED)
            addAction(UsbManager.ACTION_USB_DEVICE_DETACHED)
        }
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            registerReceiver(usbReceiver, f, RECEIVER_NOT_EXPORTED)
        } else {
            registerReceiver(usbReceiver, f)
        }

        Ks01Service.statusListener = { st -> uiHandler.post { applyLiveStatusTick(st) } }
        MediaBridgeService.listener = { _ -> uiHandler.post { updateOnboardRow() } }

        val restored = pendingSnapshot != null
        restoreSessionSnapshot()
        buildRootUi()
        connectAsync(requestPermission = true)
        if (!welcomeShownThisSession && Updater.shouldShowWelcome(this)) {
            welcomeShownThisSession = true
            uiHandler.post { Updater.showWelcomeDialog(this) }
        }
        if (!restored) {
            Updater.checkInBackground(this, manual = false)
        }
    }

    internal fun recreatePreservingState() {
        pendingSnapshot = captureSessionSnapshot()
        recreate()
    }

    private fun captureSessionSnapshot(): SessionSnapshot = SessionSnapshot(
        slots = Array(slots.size) { i ->
            val s = slots[i]
            PresetSlot(
                name = s.name,
                preampDb = s.preampDb,
                balanceDb = s.balanceDb,
                softClip = s.softClip,
                autoHeadroom = s.autoHeadroom,
                crossfeed = s.crossfeed,
                bands = Array(s.bands.size) { j -> s.bands[j].copy() }
            )
        },
        shortSlotNames = shortSlotNames.copyOf(),
        activeSlot = activeSlot,
        selectedBand = selectedBand,
        visibleBands = visibleBands,
        peqEnabled = peqEnabled,
        protectSlots = protectSlots,
        stereoWidthPct = stereoWidthPct,
        loudnessPct = loudnessPct,
        rateProfileEn = rateProfileEn,
        profFilter = profFilter.copyOf(),
        profDpll = profDpll.copyOf(),
        fwVersion = fwVersion,
        flashDirty = flashDirty,
        liveSampleRateHz = liveSampleRateHz,
        liveIsDsd = liveIsDsd,
        liveTempC = liveTempC,
        liveThermalFlags = liveThermalFlags,
        liveBitDepth = liveBitDepth,
        liveStreaming = liveStreaming,
        liveUnderruns = liveUnderruns,
        liveLevelValid = liveLevelValid,
        liveLevelDsd = liveLevelDsd,
        livePeakL = livePeakL,
        livePeakR = livePeakR,
        lastRxFrames = lastRxFrames,
        hwVolPct = hwVolPct,
        hwMuted = hwMuted,
        dacFilter = dacFilter,
        lastAutoTrimDb = lastAutoTrimDb,
        dpllBw = dpllBw,
        antiStandby = antiStandby,
        thdC2 = thdC2,
        thdC3 = thdC3,
        volMode = volMode,
        maxVol = maxVol,
        startupVol = startupVol,
        softRamp = softRamp,
        oledEnabled = oledEnabled,
        oledMode = oledMode,
        oledTimeout = oledTimeout,
        oledBrightness = oledBrightness,
        oledFlip = oledFlip,
        oledMarquee = oledMarquee,
        btnMap = btnMap.copyOf(),
        currentTab = currentTab
    )

    private fun restoreSessionSnapshot() {
        val snap = pendingSnapshot ?: return
        pendingSnapshot = null
        snap.slots.copyInto(slots)
        snap.shortSlotNames.copyInto(shortSlotNames)
        activeSlot = snap.activeSlot
        selectedBand = snap.selectedBand
        visibleBands = snap.visibleBands
        peqEnabled = snap.peqEnabled
        protectSlots = snap.protectSlots
        stereoWidthPct = snap.stereoWidthPct
        loudnessPct = snap.loudnessPct
        rateProfileEn = snap.rateProfileEn
        snap.profFilter.copyInto(profFilter)
        snap.profDpll.copyInto(profDpll)
        fwVersion = snap.fwVersion
        flashDirty = snap.flashDirty
        liveSampleRateHz = snap.liveSampleRateHz
        liveIsDsd = snap.liveIsDsd
        liveTempC = snap.liveTempC
        liveThermalFlags = snap.liveThermalFlags
        liveBitDepth = snap.liveBitDepth
        liveStreaming = snap.liveStreaming
        liveUnderruns = snap.liveUnderruns
        liveLevelValid = snap.liveLevelValid
        liveLevelDsd = snap.liveLevelDsd
        livePeakL = snap.livePeakL
        livePeakR = snap.livePeakR
        lastRxFrames = snap.lastRxFrames
        hwVolPct = snap.hwVolPct
        hwMuted = snap.hwMuted
        dacFilter = snap.dacFilter
        lastAutoTrimDb = snap.lastAutoTrimDb
        dpllBw = snap.dpllBw
        antiStandby = snap.antiStandby
        thdC2 = snap.thdC2
        thdC3 = snap.thdC3
        volMode = snap.volMode
        maxVol = snap.maxVol
        startupVol = snap.startupVol
        softRamp = snap.softRamp
        oledEnabled = snap.oledEnabled
        oledMode = snap.oledMode
        oledTimeout = snap.oledTimeout
        oledBrightness = snap.oledBrightness
        oledFlip = snap.oledFlip
        oledMarquee = snap.oledMarquee
        snap.btnMap.copyInto(btnMap)
        currentTab = snap.currentTab.coerceIn(0, 3)
    }

    private data class SessionSnapshot(
        val slots: Array<PresetSlot>,
        val shortSlotNames: Array<String>,
        val activeSlot: Int,
        val selectedBand: Int,
        val visibleBands: Int,
        val peqEnabled: Boolean,
        val protectSlots: Boolean,
        val stereoWidthPct: Int,
        val loudnessPct: Int,
        val rateProfileEn: Boolean,
        val profFilter: IntArray,
        val profDpll: IntArray,
        val fwVersion: Int,
        val flashDirty: Boolean,
        val liveSampleRateHz: Long,
        val liveIsDsd: Boolean,
        val liveTempC: Int,
        val liveThermalFlags: Int,
        val liveBitDepth: Int,
        val liveStreaming: Boolean?,
        val liveUnderruns: Long?,
        val liveLevelValid: Boolean,
        val liveLevelDsd: Boolean,
        val livePeakL: Float,
        val livePeakR: Float,
        val lastRxFrames: Long?,
        val hwVolPct: Int,
        val hwMuted: Boolean,
        val dacFilter: Int,
        val lastAutoTrimDb: Float?,
        val dpllBw: Int,
        val antiStandby: Boolean,
        val thdC2: Int,
        val thdC3: Int,
        val volMode: Int,
        val maxVol: Int,
        val startupVol: Int,
        val softRamp: Boolean,
        val oledEnabled: Boolean,
        val oledMode: Int,
        val oledTimeout: Int,
        val oledBrightness: Int,
        val oledFlip: Boolean,
        val oledMarquee: Int,
        val btnMap: IntArray,
        val currentTab: Int
    )

    companion object {
        private var pendingSnapshot: SessionSnapshot? = null
        private var welcomeShownThisSession = false
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        if (intent.action == UsbManager.ACTION_USB_DEVICE_ATTACHED) {
            connectAsync(requestPermission = true)
        }
    }

    override fun onResume() {
        super.onResume()
        if (currentTab == 1 && ::tabContent.isInitialized) renderCurrentTab()
        updateOnboardRow()
        if (!hid.isConnected) {
            connectAsync(requestPermission = false)
        } else if (MediaBridgeService.isShowTitleEnabled(this)) {
            MediaBridgeService.resyncNow(applicationContext, force = false)
        }
    }

    override fun onPause() {
        SpAnim.stop()
        super.onPause()
    }

    override fun onDestroy() {
        SpAnim.stop()
        super.onDestroy()
        Ks01Service.statusListener = null
        MediaBridgeService.listener = null
        try { unregisterReceiver(usbReceiver) } catch (_: Exception) {}
    }

    internal fun connectAsync(requestPermission: Boolean) {
        Ks01Service.usbExec.execute {
            val msg = hid.tryConnect(requestPermission)
            uiHandler.post { updateHeaderLine(if (hid.isConnected) null else msg) }
            if (hid.isConnected) onConnectedSync()
        }
    }

    private fun onConnectedSync() {
        Ks01Service.start(applicationContext)
        MediaBridgeService.resyncNow(applicationContext, force = true)
        hid.setTimeNow()
        pullFullStateFromDongle()
    }

    internal fun pullFullStateFromDongle() {
        val st = hid.getStatus() ?: return
        val ext = hid.getExtStatus()
        val count = ext?.bandCount?.coerceIn(10, PeqDefaults.NUM_BANDS) ?: 10
        val pulledBands = Array(PeqDefaults.NUM_BANDS) { idx ->
            if (idx < count) hid.getPeqBand(idx) else null
        }
        uiHandler.post { applyFullStatus(st, ext, pulledBands) }
    }

    private fun applyLiveStatusTick(st: DeviceStatus?) {
        if (st == null) {
            liveStreaming = null
            liveLevelValid = false
            liveLevelDsd = false
            lastRxFrames = null
            if (!hid.isConnected) updateHeaderLine()
            if (currentTab == 1) refreshSignalPathIfChanged()
            return
        }
        val rx = st.usbRxFrames
        val prev = lastRxFrames
        liveStreaming = if (rx != null && prev != null) rx != prev else null
        lastRxFrames = rx
        liveUnderruns = st.underrunCount
        liveSampleRateHz = st.sampleRateHz
        liveIsDsd = st.isDsd
        liveTempC = st.tempC
        updateHeaderLine()

        if (!draggingVol) {
            hwVolPct = st.volPct
            hwMuted = st.isMuted
            updateVolumeRow()
        }
        if (st.activeSlot != activeSlot) {
            activeSlot = st.activeSlot
            Ks01Service.usbExec.execute { pullFullStateFromDongle() }
        }
        refreshOledPreviewTiles()
        if (currentTab == 1) {
            refreshSignalPathIfChanged()
            Ks01Service.usbExec.execute {
                val ext = hid.getExtStatus() ?: return@execute
                uiHandler.post {
                    liveThermalFlags = ext.thermalFlags
                    liveBitDepth = ext.bitDepth
                    liveLevelValid = ext.levelValid
                    liveLevelDsd = ext.levelDsd
                    livePeakL = ext.levelPeakL
                    livePeakR = ext.levelPeakR
                    if (currentTab == 1) refreshSignalPathIfChanged()
                }
            }
        }
    }

    private fun applyFullStatus(st: DeviceStatus, ext: ExtStatus?, bands: Array<PeqBand?>) {
        liveSampleRateHz = st.sampleRateHz
        liveIsDsd = st.isDsd
        liveTempC = st.tempC
        peqEnabled = st.peqEnabled
        activeSlot = st.activeSlot.coerceIn(0, PeqDefaults.NUM_SLOTS - 1)
        dacFilter = st.dacFilter
        volMode = st.volMode
        maxVol = st.maxVolPct
        startupVol = st.startupVolPct
        softRamp = st.softRamp
        dpllBw = st.dpllBw
        antiStandby = st.antiStandby
        oledEnabled = st.oledEnabled
        oledTimeout = st.oledTimeoutSec
        oledBrightness = st.oledBrightness
        oledFlip = st.oledFlip180
        oledMode = st.oledMode
        oledMarquee = st.oledMarqueeSpeed
        st.btnMap.copyInto(btnMap)
        hwVolPct = st.volPct
        hwMuted = st.isMuted
        if (ext != null) {
            fwVersion = ext.fwVersion
            liveThermalFlags = ext.thermalFlags
            liveBitDepth = ext.bitDepth
            liveLevelValid = ext.levelValid
            liveLevelDsd = ext.levelDsd
            livePeakL = ext.levelPeakL
            livePeakR = ext.levelPeakR
            stereoWidthPct = ext.stereoWidthPct
            loudnessPct = ext.loudnessPct
            rateProfileEn = ext.rateProfileEn
            ext.profFilter.copyInto(profFilter)
            ext.profDpll.copyInto(profDpll)
            if (ext.activeSlotName.isNotBlank()) {
                shortSlotNames[activeSlot] = ext.activeSlotName.take(8).uppercase()
            }
        }

        val slot = slots[activeSlot]
        slot.preampDb = st.preampDb
        slot.balanceDb = st.balanceDb
        slot.softClip = st.softClip
        slot.autoHeadroom = st.autoHeadroom
        lastAutoTrimDb = st.autoTrimDb
        slot.crossfeed = st.crossfeed
        for (i in 0 until PeqDefaults.NUM_BANDS) bands[i]?.let { slot.bands[i] = it }
        val needed = PeqDefaults.minBandsForSlot(slot.bands)
        if (needed > visibleBands) visibleBands = needed
        if (selectedBand >= visibleBands) selectedBand = 0

        updateHeaderLine()
        updateVolumeRow()
        renderCurrentTab()
    }

    internal fun buildOledLiveState(): OledLiveState {
        val s = slots[activeSlot]
        return OledLiveState(
            sampleRateHz = liveSampleRateHz,
            isDsd = liveIsDsd,
            volPct = hwVolPct,
            isMuted = hwMuted,
            presetName = s.name,
            filterShort = filterShorts.getOrElse(dacFilter) { "FLIN" },
            tempC = liveTempC,
            bands = s.bands,
            preampDb = s.preampDb,
            peqEnabled = peqEnabled,
            bitDepth = liveBitDepth
        )
    }

    internal fun refreshOledPreviewTiles() {
        if (currentTab != 2) return
        val live = buildOledLiveState()
        for (i in 0..8) oledTiles[i]?.bind(live, i == oledMode)
    }

    internal fun markDirty() {
        if (!flashDirty) {
            flashDirty = true
            updateSaveStatus()
        }
        if (autoSaveFlash) {
            uiHandler.removeCallbacks(autoSaveRunnable)
            uiHandler.postDelayed(autoSaveRunnable, 3000L)
        }
    }

    private fun updateSaveStatus() {
        if (flashDirty) {
            saveStatusTv.text = "SAVE"
            val fill = Palette.withAlpha(Palette.ACCENT, if (Palette.isLight) 42 else 48)
            saveStatusTv.background = pillBox(fill, Palette.ACCENT, strokeDp = 1)
            saveStatusTv.setTextColor(Palette.readable(Palette.ACCENT, Palette.SURFACE))
            saveStatusTv.applyTabular(bold = true)
            saveStatusTv.isClickable = true
        } else {
            saveStatusTv.text = "Saved"
            saveStatusTv.background = pillBox(Palette.SURFACE_ALT, Palette.HAIRLINE, strokeDp = 1)
            saveStatusTv.setTextColor(Palette.SECONDARY)
            saveStatusTv.applyTabular(bold = false)
            saveStatusTv.isClickable = false
        }
    }

    private fun updateHeaderLine(offlineHint: String? = null) {
        val ok = hid.isConnected
        statusDot.background = GradientDrawable().apply {
            shape = GradientDrawable.OVAL
            setColor(if (ok) Palette.ACCENT else Palette.MUTED_DIM)
        }
        if (ok) {
            val mode = if (liveIsDsd) "DSD" else "PCM"
            val rate = if (liveSampleRateHz >= 1000L) "%.1fk".format(liveSampleRateHz / 1000.0) else "$liveSampleRateHz"
            val temp = if (liveTempC > 0) "  ${liveTempC}\u00B0C" else ""
            val therm = when {
                (liveThermalFlags and 0x02) != 0 -> "  THERMAL MUTE"
                (liveThermalFlags and 0x01) != 0 -> "  THERMAL WARN"
                (liveThermalFlags and 0x04) != 0 -> "  TEMP ERR"
                else -> ""
            }
            statusLineTv.text = "OpenKS01  $mode $rate$temp$therm"
            statusLineTv.setTextColor(
                if ((liveThermalFlags and 0x07) != 0) Color.parseColor("#E05263") else Palette.TEXT
            )
        } else {
            val hint = offlineHint?.takeIf { it.isNotBlank() && !it.startsWith("No OpenKS01") } ?: "Offline - tap to connect"
            statusLineTv.text = "OpenKS01  $hint"
            statusLineTv.setTextColor(Palette.SECONDARY)
        }
    }

    internal fun updateOnboardRow() {
        val needed = MediaBridgeService.isShowTitleEnabled(this) && !MediaBridgeService.isEnabled(this)
        onboardRow.visibility = if (needed) View.VISIBLE else View.GONE
    }

    internal fun updateVolumeRow() {
        volSeek.max = maxVol.coerceIn(10, 100)
        volSeek.progress = hwVolPct.coerceIn(0, volSeek.max)
        volPctTv.text = "%3d%%".format(hwVolPct)
        volPctTv.setTextColor(if (hwMuted) Palette.SECONDARY else Palette.TEXT)
        muteBtn.text = if (hwMuted) "MUTED" else "MUTE"
        if (hwMuted) {
            muteBtn.background = pillBox(Palette.withAlpha(Palette.ACCENT, 40), Palette.ACCENT, strokeDp = 1)
            muteBtn.setTextColor(Palette.readable(Palette.ACCENT, Palette.SURFACE_ALT))
        } else {
            muteBtn.background = pillBox(Palette.SURFACE, Palette.HAIRLINE, strokeDp = 1)
            muteBtn.setTextColor(Palette.SECONDARY)
        }
        muteBtn.applyTabular(bold = hwMuted)
    }

    internal fun computeGraphHeightPx(): Int {
        val screenDp = resources.displayMetrics.heightPixels / resources.displayMetrics.density
        val availForGraph = (screenDp * 0.33f).coerceIn(220f, 310f)
        return (availForGraph * resources.displayMetrics.density).roundToInt()
    }

    private fun buildRootUi() {
        window?.statusBarColor = Palette.SURFACE
        window?.navigationBarColor = Palette.SURFACE
        WindowCompat.getInsetsController(window, window.decorView)?.apply {
            isAppearanceLightStatusBars = Palette.isLight
            isAppearanceLightNavigationBars = Palette.isLight
        }

        val root = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setBackgroundColor(Palette.BG)
        }

        ViewCompat.setOnApplyWindowInsetsListener(root) { v, insets ->
            val bars = insets.getInsets(WindowInsetsCompat.Type.systemBars())
            v.setPadding(0, bars.top, 0, bars.bottom)
            insets
        }

        // Compact Sticky Mixer Header (surface-elevated, no spreadsheet dividers)
        val header = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            background = GradientDrawable().apply {
                shape = GradientDrawable.RECTANGLE
                val r = dp(18).toFloat()
                cornerRadii = floatArrayOf(0f, 0f, 0f, 0f, r, r, r, r)
                setColor(Palette.SURFACE)
            }
            setPadding(dp(12), dp(6), dp(12), dp(10))
            elevation = dp(2).toFloat()
        }

        // Row 1: connection status + Save pill
        val statusRow = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            minimumHeight = dp(48)
            setOnClickListener { if (!hid.isConnected) connectAsync(requestPermission = true) }
        }
        statusDot = View(this).apply {
            background = GradientDrawable().apply { shape = GradientDrawable.OVAL; setColor(Palette.MUTED_DIM) }
        }
        statusRow.addView(statusDot, LinearLayout.LayoutParams(dp(8), dp(8)).apply { rightMargin = dp(8) })

        statusLineTv = TextView(this).apply {
            text = "OpenKS01  Offline - tap to connect"
            textSize = 13f
            applyTabular(bold = true)
            setTextColor(Palette.SECONDARY)
            maxLines = 1
            ellipsize = TextUtils.TruncateAt.END
        }
        statusRow.addView(statusLineTv, LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f).apply { rightMargin = dp(8) })

        saveStatusTv = TextView(this).apply {
            text = "Saved"
            textSize = 12f
            letterSpacing = 0.04f
            applyTabular()
            setTextColor(Palette.SECONDARY)
            gravity = Gravity.CENTER
            minWidth = dp(68)
            minimumHeight = dp(48)
            setPadding(dp(14), 0, dp(14), 0)
            setOnClickListener {
                if (!flashDirty) return@setOnClickListener
                performHapticFeedback(HapticFeedbackConstants.CLOCK_TICK)
                Ks01Service.usbExec.execute {
                    val ok = hid.saveToFlash()
                    uiHandler.post {
                        if (ok) {
                            flashDirty = false
                            updateSaveStatus()
                            Toast.makeText(this@MainActivity, "Saved to KS01 Flash", Toast.LENGTH_SHORT).show()
                        } else {
                            Toast.makeText(this@MainActivity, "Connect KS01 first", Toast.LENGTH_SHORT).show()
                        }
                    }
                }
            }
        }
        statusRow.addView(saveStatusTv, LinearLayout.LayoutParams(WRAP_CONTENT, dp(36)))
        header.addView(statusRow, LinearLayout.LayoutParams(MATCH_PARENT, dp(48)))

        // Row 2: rounded volume pill strip
        val volRow = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            background = roundedBox(Palette.SURFACE_ALT, Palette.HAIRLINE, radiusDp = 14)
            minimumHeight = dp(48)
            setPadding(dp(12), dp(2), dp(6), dp(2))
        }
        volRow.addView(TextView(this).apply {
            text = "VOL"
            textSize = 10.5f
            letterSpacing = 0.08f
            typeface = Typeface.create("sans-serif-medium", Typeface.NORMAL)
            setTextColor(Palette.SECONDARY)
        }, LinearLayout.LayoutParams(WRAP_CONTENT, WRAP_CONTENT).apply { rightMargin = dp(4) })

        volSeek = SeekBar(this).apply {
            max = 100
            progress = hwVolPct
            progressTintList = ColorStateList.valueOf(Palette.ACCENT)
            progressBackgroundTintList = ColorStateList.valueOf(Palette.HAIRLINE)
            thumbTintList = ColorStateList.valueOf(Palette.ACCENT)
            minimumHeight = dp(48)
            setOnSeekBarChangeListener(object : SeekBar.OnSeekBarChangeListener {
                override fun onProgressChanged(sb: SeekBar?, p: Int, fromUser: Boolean) {
                    if (!fromUser) return
                    hwVolPct = p
                    hwMuted = false
                    updateVolumeRow()
                    val now = System.currentTimeMillis()
                    if (now - lastVolSendMs >= 30L) {
                        lastVolSendMs = now
                        if ((volMode and 0x01) == 0) Ks01Service.syncPhoneVolumeFromApp(this@MainActivity, p, false)
                        Ks01Service.usbExec.execute { hid.setHwVolume(p, 0) }
                    }
                }
                override fun onStartTrackingTouch(sb: SeekBar?) { draggingVol = true }
                override fun onStopTrackingTouch(sb: SeekBar?) {
                    draggingVol = false
                    val p = sb?.progress ?: hwVolPct
                    if ((volMode and 0x01) == 0) Ks01Service.syncPhoneVolumeFromApp(this@MainActivity, p, false)
                    Ks01Service.usbExec.execute {
                        hid.setHwVolume(p, 0)
                        Ks01Service.refreshNotification()
                    }
                    refreshOledPreviewTiles()
                }
            })
        }
        volRow.addView(volSeek, LinearLayout.LayoutParams(0, dp(48), 1f))

        volPctTv = TextView(this).apply {
            text = "%3d%%".format(hwVolPct)
            textSize = 13f
            applyTabular(bold = true)
            setTextColor(Palette.TEXT)
            gravity = Gravity.END or Gravity.CENTER_VERTICAL
            minWidth = dp(40)
        }
        volRow.addView(volPctTv, LinearLayout.LayoutParams(WRAP_CONTENT, WRAP_CONTENT).apply { rightMargin = dp(8) })

        muteBtn = TextView(this).apply {
            text = "MUTE"
            textSize = 11f
            letterSpacing = 0.05f
            applyTabular()
            setTextColor(Palette.SECONDARY)
            gravity = Gravity.CENTER
            minWidth = dp(60)
            minimumHeight = dp(48)
            setPadding(dp(10), 0, dp(10), 0)
            setOnClickListener {
                performHapticFeedback(HapticFeedbackConstants.CLOCK_TICK)
                hwMuted = !hwMuted
                updateVolumeRow()
                val v = hwVolPct
                val m = if (hwMuted) 1 else 0
                if ((volMode and 0x01) == 0) Ks01Service.syncPhoneVolumeFromApp(this@MainActivity, v, hwMuted)
                Ks01Service.usbExec.execute {
                    hid.setHwVolume(v, m)
                    Ks01Service.refreshNotification()
                }
                refreshOledPreviewTiles()
            }
        }
        volRow.addView(muteBtn, LinearLayout.LayoutParams(WRAP_CONTENT, dp(36)))
        header.addView(volRow, LinearLayout.LayoutParams(MATCH_PARENT, dp(48)))
        root.addView(header, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT))

        // Auto-hiding Notification Access banner pill
        onboardRow = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            background = roundedBox(Palette.SURFACE, Palette.HAIRLINE, radiusDp = 12)
            minimumHeight = dp(48)
            setPadding(dp(14), 0, dp(8), 0)
        }
        onboardRow.addView(TextView(this).apply {
            text = "OLED Now Playing sync is off"
            textSize = 12.5f
            setTextColor(Palette.SECONDARY)
            maxLines = 1
            ellipsize = TextUtils.TruncateAt.END
        }, LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f))
        onboardRow.addView(TextView(this).apply {
            text = "ENABLE"
            textSize = 12f
            letterSpacing = 0.06f
            applyTabular(bold = true)
            setTextColor(Palette.readable(Palette.ACCENT, Palette.SURFACE))
            gravity = Gravity.CENTER
            minWidth = dp(64)
            minimumHeight = dp(48)
            setOnClickListener { startActivity(Intent(Settings.ACTION_NOTIFICATION_LISTENER_SETTINGS)) }
        })
        root.addView(onboardRow, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply {
            setMargins(dp(12), dp(8), dp(12), 0)
        })
        updateOnboardRow()

        // Main scrollable content area
        val scroll = ScrollView(this).apply {
            isVerticalScrollBarEnabled = false
            isFillViewport = true
        }
        tabContent = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setBackgroundColor(Palette.BG)
        }
        scroll.addView(tabContent, MATCH_PARENT, WRAP_CONTENT)
        root.addView(scroll, LinearLayout.LayoutParams(MATCH_PARENT, 0, 1f))

        // Bottom Navigation Bar: EQ | Signal Path | Device | Buttons
        tabBar = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            background = GradientDrawable().apply {
                shape = GradientDrawable.RECTANGLE
                val r = dp(18).toFloat()
                cornerRadii = floatArrayOf(r, r, r, r, 0f, 0f, 0f, 0f)
                setColor(Palette.SURFACE)
            }
            setPadding(dp(8), dp(6), dp(8), dp(6))
            elevation = dp(4).toFloat()
        }
        root.addView(tabBar, LinearLayout.LayoutParams(MATCH_PARENT, dp(64)))

        setContentView(root)
        updateSaveStatus()
        updateVolumeRow()
        renderTabs()
        renderCurrentTab()
    }

    private fun renderTabs() {
        tabBar.removeAllViews()
        listOf("EQ", "Signal Path", "Device", "Buttons").forEachIndexed { idx, name ->
            val active = idx == currentTab
            val cell = LinearLayout(this).apply {
                orientation = LinearLayout.VERTICAL
                gravity = Gravity.CENTER
                minimumHeight = dp(48)
                background = if (active) {
                    pillBox(
                        Palette.withAlpha(Palette.ACCENT, if (Palette.isLight) 34 else 38),
                        Palette.withAlpha(Palette.ACCENT, 110),
                        strokeDp = 1
                    )
                } else {
                    null
                }
                setOnClickListener {
                    if (currentTab != idx) {
                        performHapticFeedback(HapticFeedbackConstants.CLOCK_TICK)
                        currentTab = idx
                        renderTabs()
                        renderCurrentTab()
                    }
                }
            }
            cell.addView(TextView(this).apply {
                text = name
                textSize = 12f
                gravity = Gravity.CENTER
                applyTabular(bold = active)
                setTextColor(
                    if (active) Palette.readable(Palette.ACCENT, Palette.SURFACE)
                    else Palette.SECONDARY
                )
                maxLines = 1
            })
            tabBar.addView(cell, LinearLayout.LayoutParams(0, dp(48), 1f).apply {
                setMargins(dp(3), 0, dp(3), 0)
            })
        }
    }

    internal fun switchToTab(idx: Int) {
        if (currentTab == idx) return
        currentTab = idx
        renderTabs()
        renderCurrentTab()
    }

    internal fun renderCurrentTab() {
        SpAnim.stop()
        eqView = null
        gainKnob = null; freqKnob = null; qKnob = null
        bandChipScroll = null
        bandHeaderTv = null; filterTypePillTv = null; chPillTv = null
        preampCell = null; balanceCell = null
        slotTabViews = arrayOfNulls(PeqDefaults.NUM_SLOTS)
        bandCellViews = arrayOfNulls(PeqDefaults.NUM_BANDS)
        oledTiles = arrayOfNulls(9)
        tabContent.removeAllViews()
        tabContent.setPadding(0, 0, 0, 0)
        when (currentTab) {
            0 -> renderEqTab()
            1 -> renderSignalPathTab()
            2 -> renderDacOledTab()
            3 -> renderButtonsTab()
        }
    }

    internal fun ensureEditableSlot() {
        if (protectSlots && activeSlot != 3 && activeSlot != 7) {
            val src = slots[activeSlot]
            val dst = slots[3]
            dst.preampDb = src.preampDb
            dst.balanceDb = src.balanceDb
            dst.softClip = src.softClip
            dst.autoHeadroom = src.autoHeadroom
            dst.crossfeed = src.crossfeed
            for (i in 0 until PeqDefaults.NUM_BANDS) dst.bands[i] = src.bands[i].copy()
            activeSlot = 3
            val copyBands = Array(PeqDefaults.NUM_BANDS) { i -> dst.bands[i].copy() }
            val pre = dst.preampDb; val bal = dst.balanceDb; val sc = dst.softClip
            val ah = dst.autoHeadroom; val xf = dst.crossfeed; val en = peqEnabled
            Ks01Service.usbExec.execute {
                hid.switchPresetSlot(3)
                for (i in 0 until PeqDefaults.NUM_BANDS) hid.setPeqBand(i, copyBands[i])
                hid.setPreampDsp(pre, en, bal, sc, ah, xf)
            }
            refreshSlotTabsHighlight()
            refreshBandGridHighlight()
        }
    }

    internal fun updateVisibleBands(count: Int) {
        val chosen = if (count in PeqDefaults.bandCountChoices) count else 10
        visibleBands = chosen
        getSharedPreferences("openks01_prefs", Context.MODE_PRIVATE)
            .edit().putInt("visible_bands", chosen).apply()
        if (selectedBand >= chosen) selectedBand = chosen - 1

        val hasHiddenActive = (chosen until PeqDefaults.NUM_BANDS).any {
            kotlin.math.abs(slots[activeSlot].bands[it].gainDb) >= 0.05f
        }
        if (hasHiddenActive) {
            ensureEditableSlot()
            val defaults = PeqDefaults.flatBands()
            for (i in chosen until PeqDefaults.NUM_BANDS) {
                slots[activeSlot].bands[i] = defaults[i]
                sendBandAsync(i, defaults[i])
            }
        }
        renderCurrentTab()
    }

    internal fun applyApoImport(text: String) {
        val parsed = PeqDefaults.parseApoText(text)
        if (parsed == null) {
            Toast.makeText(this, "No Squiglink / Equalizer APO filters found", Toast.LENGTH_SHORT).show()
            return
        }
        ensureEditableSlot()
        val s = slots[activeSlot]
        s.preampDb = parsed.preampDb
        for (i in 0 until PeqDefaults.NUM_BANDS) s.bands[i] = parsed.bands[i].copy()
        val needed = PeqDefaults.minBandsForSlot(s.bands)
        if (needed > visibleBands) {
            visibleBands = needed
            getSharedPreferences("openks01_prefs", Context.MODE_PRIVATE)
                .edit().putInt("visible_bands", visibleBands).apply()
        }
        markDirty()
        val copyBands = Array(PeqDefaults.NUM_BANDS) { i -> s.bands[i].copy() }
        val pre = s.preampDb; val bal = s.balanceDb; val sc = s.softClip
        val ah = s.autoHeadroom; val xf = s.crossfeed; val en = peqEnabled
        Ks01Service.usbExec.execute {
            for (i in 0 until PeqDefaults.NUM_BANDS) hid.setPeqBand(i, copyBands[i])
            hid.setPreampDsp(pre, en, bal, sc, ah, xf)
        }
        renderCurrentTab()
        Toast.makeText(this, "Imported ${parsed.activeCount} filters into Slot ${activeSlot + 1}", Toast.LENGTH_SHORT).show()
    }

    private fun refreshSlotTabsHighlight() {
        for (i in 0 until PeqDefaults.NUM_SLOTS) {
            val tv = slotTabViews[i] ?: continue
            val active = i == activeSlot
            tv.applyTabular(bold = active)
            if (active) {
                tv.background = pillBox(Palette.withAlpha(Palette.ACCENT, if (Palette.isLight) 34 else 40), Palette.ACCENT, strokeDp = 1)
                tv.setTextColor(Palette.readable(Palette.ACCENT, Palette.SURFACE))
            } else {
                tv.background = pillBox(Palette.SURFACE, Palette.HAIRLINE, strokeDp = 1)
                tv.setTextColor(Palette.SECONDARY)
            }
        }
    }

    internal fun sendPreampAsync() {
        markDirty()
        val s = slots[activeSlot]
        val pre = s.preampDb; val en = peqEnabled; val bal = s.balanceDb
        val sc = s.softClip; val ah = s.autoHeadroom; val xf = s.crossfeed
        Ks01Service.usbExec.execute { hid.setPreampDsp(pre, en, bal, sc, ah, xf) }
    }

    private val pendingBands = java.util.concurrent.ConcurrentHashMap<Int, PeqBand>()
    private val bandDrainScheduled = java.util.concurrent.atomic.AtomicBoolean(false)

    internal fun sendBandAsync(idx: Int, band: PeqBand) {
        markDirty()
        pendingBands[idx] = band.copy()
        if (bandDrainScheduled.compareAndSet(false, true)) {
            Ks01Service.usbExec.execute {
                try {
                    while (pendingBands.isNotEmpty()) {
                        val keys = pendingBands.keys.toList()
                        for (k in keys) {
                            val b = pendingBands.remove(k) ?: continue
                            hid.setPeqBand(k, b)
                        }
                    }
                } finally {
                    bandDrainScheduled.set(false)
                    if (pendingBands.isNotEmpty() && bandDrainScheduled.compareAndSet(false, true)) {
                        Ks01Service.usbExec.execute {
                            try {
                                val keys = pendingBands.keys.toList()
                                for (k in keys) {
                                    val b = pendingBands.remove(k) ?: continue
                                    hid.setPeqBand(k, b)
                                }
                            } finally {
                                bandDrainScheduled.set(false)
                            }
                        }
                    }
                }
            }
        }
    }

    internal fun sendDacAsync() {
        markDirty()
        val f = dacFilter; val c2 = thdC2.toShort(); val c3 = thdC3.toShort()
        val dpll = dpllBw; val asb = antiStandby
        Ks01Service.usbExec.execute { hid.setDacAdvanced(f, c2, c3, dpll, asb) }
    }

    internal fun sendVolCfgAsync() {
        markDirty()
        val vm = volMode; val mx = maxVol; val st = startupVol; val sr = softRamp
        Ks01Service.usbExec.execute { hid.setVolumeCfg(vm, mx, st, sr) }
    }

    internal fun sendOledAsync() {
        markDirty()
        val en = oledEnabled; val to = oledTimeout; val br = oledBrightness
        val fl = oledFlip; val md = oledMode; val mq = oledMarquee
        Ks01Service.usbExec.execute { hid.setOledCfg(en, to, br, fl, md, mq) }
    }

    internal fun sendExtDspAsync() {
        markDirty()
        val w = stereoWidthPct; val l = loudnessPct; val pe = rateProfileEn
        val pf = profFilter.copyOf(); val pd = profDpll.copyOf()
        Ks01Service.usbExec.execute { hid.setExtDsp(w, l, pe, pf, pd) }
    }

    internal fun pickEkfToFlash() {
        val intent = Intent(Intent.ACTION_OPEN_DOCUMENT).apply {
            addCategory(Intent.CATEGORY_OPENABLE)
            type = "*/*"
        }
        @Suppress("DEPRECATION")
        startActivityForResult(intent, 4201)
    }

    @Deprecated("Deprecated in Java")
    override fun onActivityResult(requestCode: Int, resultCode: Int, data: Intent?) {
        @Suppress("DEPRECATION")
        super.onActivityResult(requestCode, resultCode, data)
        if (requestCode == 4201 && resultCode == RESULT_OK) {
            val uri = data?.data ?: return
            EkfFlasher.startFlashDialog(this, uri)
        }
    }
}
