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
import android.view.View
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.SeekBar
import android.widget.TextView
import android.widget.Toast
import androidx.activity.result.contract.ActivityResultContracts
import androidx.appcompat.app.AppCompatActivity
import androidx.core.content.ContextCompat
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat
import kotlin.math.abs
import kotlin.math.roundToInt

class MainActivity : AppCompatActivity() {
    private lateinit var hid: Ks01UsbHid
    private val uiHandler = Handler(Looper.getMainLooper())
    private val slots = PeqDefaults.defaultSlots()
    private val shortSlotNames = arrayOf("TAME", "WARM", "CUSTOM", "FLAT")

    private var activeSlot = 0
    private var selectedBand = 0
    private var peqEnabled = true
    private var protectSlots = true
    private var flashDirty = false

    private var liveSampleRateHz = 48000L
    private var liveIsDsd = false
    private var liveTempC = 0

    private var hwVolPct = 25
    private var hwMuted = false
    private var draggingVol = false
    private var lastVolSendMs = 0L

    private var dacFilter = 4
    private var dpllBw = 5
    private var antiStandby = true
    private var thdC2 = 0
    private var thdC3 = 0
    private var volMode = 1
    private var maxVol = 100
    private var startupVol = 25
    private var softRamp = true
    private var oledEnabled = true
    private var oledMode = 0
    private var oledTimeout = 15
    private var oledBrightness = 128
    private var oledFlip = false
    private var oledMarquee = 2
    private val btnMap = intArrayOf(1, 4, 6, 2, 5, 3, 9, 10)

    private lateinit var statusDot: View
    private lateinit var statusLineTv: TextView
    private lateinit var saveStatusTv: TextView
    private lateinit var onboardRow: LinearLayout
    private lateinit var volSeek: SeekBar
    private lateinit var volPctTv: TextView
    private lateinit var muteBtn: TextView
    private lateinit var tabBar: LinearLayout
    private lateinit var tabContent: LinearLayout

    // EQ live widget refs (updated in place without rebuilding the scroll tree)
    private var eqView: EqCurveView? = null
    private var gainCell: ScrubValueCell? = null
    private var freqCell: ScrubValueCell? = null
    private var qCell: ScrubValueCell? = null
    private var preampCell: ScrubValueCell? = null
    private var balanceCell: ScrubValueCell? = null
    private var slotTabViews: Array<TextView?> = arrayOfNulls(4)
    private var bandCellViews: Array<View?> = arrayOfNulls(10)
    private var oledTiles: Array<OledPreviewTile?> = arrayOfNulls(6)

    private var currentTab = 0

    private val filterNames = arrayOf(
        "Apodizing Fast",
        "Fast Linear",
        "Slow Linear",
        "Fast Min Phase",
        "Slow Min Phase (Warm)",
        "Corrected Min Fast",
        "Brick Wall"
    )
    private val filterShorts = arrayOf("APOD", "FLIN", "SLIN", "FMIN", "SMIN", "HYBR", "BRIK")
    private val oledModes = arrayOf("Dashboard", "Stereo VU", "16-Band", "PEQ Curve", "Scope", "Minimal")
    private val marqueeSpeeds = arrayOf("Static", "Very Slow", "Slow (Smooth)", "Normal", "Fast")
    private val xfeedLabels = arrayOf("Off", "Low", "Med", "High")
    private val volModeNames = arrayOf("Synced OS Volume", "Independent HW")
    private val btnActions = arrayOf(
        "None", "Vol +", "Vol -", "Play/Pause", "Next Track", "Prev Track",
        "Cycle Preset", "Mute Toggle", "Toggle OLED", "Cycle OLED Mode",
        "Toggle PEQ", "Next Filter", "Flip OLED 180", "Toggle Vol Mode"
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
                        updateHeaderLine()
                    }
                }
            }
        }
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        hid = Ks01UsbHid.shared(this)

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

        buildRootUi()
        connectAsync(requestPermission = true)
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        if (intent.action == UsbManager.ACTION_USB_DEVICE_ATTACHED) {
            connectAsync(requestPermission = true)
        }
    }

    override fun onResume() {
        super.onResume()
        updateOnboardRow()
        if (!hid.isConnected) connectAsync(requestPermission = false)
    }

    override fun onDestroy() {
        super.onDestroy()
        Ks01Service.statusListener = null
        MediaBridgeService.listener = null
        try { unregisterReceiver(usbReceiver) } catch (_: Exception) {}
    }

    private fun connectAsync(requestPermission: Boolean) {
        Ks01Service.usbExec.execute {
            val msg = hid.tryConnect(requestPermission)
            uiHandler.post { updateHeaderLine(if (hid.isConnected) null else msg) }
            if (hid.isConnected) onConnectedSync()
        }
    }

    private fun onConnectedSync() {
        Ks01Service.start(applicationContext)
        MediaBridgeService.pushCurrentToOled(applicationContext, force = true)
        pullFullStateFromDongle()
    }

    private fun pullFullStateFromDongle() {
        val st = hid.getStatus() ?: return
        val pulledBands = Array(10) { idx -> hid.getPeqBand(idx) }
        uiHandler.post { applyFullStatus(st, pulledBands) }
    }

    private fun applyLiveStatusTick(st: DeviceStatus?) {
        if (st == null) {
            if (!hid.isConnected) updateHeaderLine()
            return
        }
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
    }

    private fun applyFullStatus(st: DeviceStatus, bands: Array<PeqBand?>) {
        liveSampleRateHz = st.sampleRateHz
        liveIsDsd = st.isDsd
        liveTempC = st.tempC
        peqEnabled = st.peqEnabled
        activeSlot = st.activeSlot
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

        val slot = slots[activeSlot]
        slot.preampDb = st.preampDb
        slot.balanceDb = st.balanceDb
        slot.softClip = st.softClip
        slot.autoHeadroom = st.autoHeadroom
        slot.crossfeed = st.crossfeed
        for (i in 0..9) {
            bands[i]?.let { slot.bands[i] = it }
        }

        updateHeaderLine()
        updateVolumeRow()
        renderCurrentTab()
    }

    private fun buildOledLiveState(): OledLiveState {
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
            peqEnabled = peqEnabled
        )
    }

    private fun refreshOledPreviewTiles() {
        if (currentTab != 1) return
        val live = buildOledLiveState()
        for (i in 0..5) {
            oledTiles[i]?.bind(live, i == oledMode)
        }
    }

    private fun markDirty() {
        if (!flashDirty) {
            flashDirty = true
            updateSaveStatus()
        }
    }

    private fun updateSaveStatus() {
        if (flashDirty) {
            saveStatusTv.text = "SAVE"
            saveStatusTv.setTextColor(Palette.ACCENT)
            saveStatusTv.applyTabular(bold = true)
            saveStatusTv.isClickable = true
        } else {
            // Quiet plain status text (never styled like a button)
            saveStatusTv.text = "Saved"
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
            statusLineTv.text = "OPENKS01  $mode $rate$temp"
            statusLineTv.setTextColor(Palette.TEXT)
        } else {
            val hint = offlineHint?.takeIf { it.isNotBlank() && !it.startsWith("No OpenKS01") } ?: "OFFLINE  -  Tap to connect"
            statusLineTv.text = "OPENKS01  $hint"
            statusLineTv.setTextColor(Palette.SECONDARY)
        }
    }

    private fun updateOnboardRow() {
        onboardRow.visibility = if (MediaBridgeService.isEnabled(this)) View.GONE else View.VISIBLE
    }

    private fun updateVolumeRow() {
        volSeek.max = maxVol.coerceIn(10, 100)
        volSeek.progress = hwVolPct.coerceIn(0, volSeek.max)
        volPctTv.text = "%3d%%".format(hwVolPct)
        volPctTv.setTextColor(if (hwMuted) Palette.SECONDARY else Palette.TEXT)
        muteBtn.text = if (hwMuted) "MUTED" else "MUTE"
        muteBtn.setTextColor(if (hwMuted) Palette.ACCENT else Palette.SECONDARY)
        muteBtn.applyTabular(bold = hwMuted)
    }

    private fun buildRootUi() {
        val root = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setBackgroundColor(Palette.BG)
        }

        ViewCompat.setOnApplyWindowInsetsListener(root) { v, insets ->
            val bars = insets.getInsets(WindowInsetsCompat.Type.systemBars())
            v.setPadding(0, bars.top, 0, bars.bottom)
            insets
        }

        // Compact Merged Header: Row 1 (quiet status + rate + temp + Saved/SAVE)
        val statusRow = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            minimumHeight = dp(48)
            setPadding(dp(14), 0, dp(10), 0)
            setOnClickListener {
                if (!hid.isConnected) connectAsync(requestPermission = true)
            }
        }
        statusDot = View(this).apply {
            background = GradientDrawable().apply { shape = GradientDrawable.OVAL; setColor(Palette.MUTED_DIM) }
        }
        statusRow.addView(statusDot, LinearLayout.LayoutParams(dp(7), dp(7)).apply { rightMargin = dp(8) })

        statusLineTv = TextView(this).apply {
            text = "OPENKS01  OFFLINE  -  Tap to connect"
            textSize = 12.5f
            applyTabular()
            setTextColor(Palette.SECONDARY)
            maxLines = 1
            ellipsize = TextUtils.TruncateAt.END
        }
        statusRow.addView(statusLineTv, LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f).apply { rightMargin = dp(8) })

        saveStatusTv = TextView(this).apply {
            text = "Saved"
            textSize = 12.5f
            applyTabular()
            setTextColor(Palette.SECONDARY)
            gravity = Gravity.CENTER
            minWidth = dp(52)
            minimumHeight = dp(48)
            setPadding(dp(8), 0, dp(8), 0)
            setOnClickListener {
                if (!flashDirty) return@setOnClickListener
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
        statusRow.addView(saveStatusTv)
        root.addView(statusRow, LinearLayout.LayoutParams(MATCH_PARENT, dp(48)))

        // Compact Merged Header: Row 2 (always-reachable HW volume slider + % + MUTE)
        val volRow = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            minimumHeight = dp(48)
            setPadding(dp(14), 0, dp(8), 0)
        }
        volRow.addView(TextView(this).apply {
            text = "VOL"
            textSize = 11f
            letterSpacing = 0.08f
            typeface = Typeface.create("sans-serif-medium", Typeface.NORMAL)
            setTextColor(Palette.SECONDARY)
        }, LinearLayout.LayoutParams(WRAP_CONTENT, WRAP_CONTENT).apply { rightMargin = dp(6) })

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
                        Ks01Service.usbExec.execute { hid.setHwVolume(p, 0) }
                    }
                }
                override fun onStartTrackingTouch(sb: SeekBar?) { draggingVol = true }
                override fun onStopTrackingTouch(sb: SeekBar?) {
                    draggingVol = false
                    val p = sb?.progress ?: hwVolPct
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
        volRow.addView(volPctTv, LinearLayout.LayoutParams(WRAP_CONTENT, WRAP_CONTENT).apply { rightMargin = dp(4) })

        muteBtn = TextView(this).apply {
            text = "MUTE"
            textSize = 11.5f
            letterSpacing = 0.06f
            applyTabular()
            setTextColor(Palette.SECONDARY)
            gravity = Gravity.CENTER
            minWidth = dp(56)
            minimumHeight = dp(48)
            setPadding(dp(8), 0, dp(8), 0)
            setOnClickListener {
                hwMuted = !hwMuted
                updateVolumeRow()
                val v = hwVolPct
                val m = if (hwMuted) 1 else 0
                Ks01Service.usbExec.execute {
                    hid.setHwVolume(v, m)
                    Ks01Service.refreshNotification()
                }
                refreshOledPreviewTiles()
            }
        }
        volRow.addView(muteBtn)
        root.addView(volRow, LinearLayout.LayoutParams(MATCH_PARENT, dp(48)))
        root.addView(makeHairline())

        // Auto-hiding Notification Access prompt (disappears once enabled)
        onboardRow = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            setBackgroundColor(Palette.SURFACE)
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
            setTextColor(Palette.ACCENT)
            gravity = Gravity.CENTER
            minWidth = dp(64)
            minimumHeight = dp(48)
            setOnClickListener { startActivity(Intent(Settings.ACTION_NOTIFICATION_LISTENER_SETTINGS)) }
        })
        root.addView(onboardRow)
        updateOnboardRow()

        // 3 Flat Underline Tabs (48dp)
        tabBar = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            setBackgroundColor(Palette.BG)
        }
        root.addView(tabBar, LinearLayout.LayoutParams(MATCH_PARENT, dp(48)))
        root.addView(makeHairline())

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

        setContentView(root)
        updateSaveStatus()
        updateVolumeRow()
        renderTabs()
        renderCurrentTab()
    }

    private fun renderTabs() {
        tabBar.removeAllViews()
        listOf("EQ", "DAC & OLED", "BUTTONS").forEachIndexed { idx, name ->
            val active = idx == currentTab
            val cell = LinearLayout(this).apply {
                orientation = LinearLayout.VERTICAL
                gravity = Gravity.CENTER
                minimumHeight = dp(48)
                setOnClickListener {
                    if (currentTab != idx) {
                        currentTab = idx
                        renderTabs()
                        renderCurrentTab()
                    }
                }
            }
            cell.addView(TextView(this).apply {
                text = name
                textSize = 12.5f
                letterSpacing = 0.06f
                gravity = Gravity.CENTER
                applyTabular(bold = active)
                setTextColor(if (active) Palette.ACCENT else Palette.SECONDARY)
            }, LinearLayout.LayoutParams(MATCH_PARENT, 0, 1f))
            cell.addView(View(this).apply {
                setBackgroundColor(if (active) Palette.ACCENT else Color.TRANSPARENT)
            }, LinearLayout.LayoutParams(MATCH_PARENT, dp(2)))
            tabBar.addView(cell, LinearLayout.LayoutParams(0, MATCH_PARENT, 1f))
        }
    }

    private fun renderCurrentTab() {
        eqView = null
        gainCell = null; freqCell = null; qCell = null
        preampCell = null; balanceCell = null
        slotTabViews = arrayOfNulls(4)
        bandCellViews = arrayOfNulls(10)
        oledTiles = arrayOfNulls(6)
        tabContent.removeAllViews()
        when (currentTab) {
            0 -> renderEqTab()
            1 -> renderDacOledTab()
            2 -> renderButtonsTab()
        }
    }

    private fun ensureEditableSlot() {
        if (protectSlots && activeSlot < 2) {
            val src = slots[activeSlot]
            val dst = slots[2]
            dst.preampDb = src.preampDb
            dst.balanceDb = src.balanceDb
            dst.softClip = src.softClip
            dst.autoHeadroom = src.autoHeadroom
            dst.crossfeed = src.crossfeed
            for (i in 0..9) dst.bands[i] = src.bands[i].copy()
            activeSlot = 2
            val copyBands = Array(10) { i -> dst.bands[i].copy() }
            val pre = dst.preampDb; val bal = dst.balanceDb; val sc = dst.softClip
            val ah = dst.autoHeadroom; val xf = dst.crossfeed; val en = peqEnabled
            Ks01Service.usbExec.execute {
                hid.switchPresetSlot(2)
                for (i in 0..9) hid.setPeqBand(i, copyBands[i])
                hid.setPreampDsp(pre, en, bal, sc, ah, xf)
            }
            // Refresh slot highlight in-place without interrupting active drag/scrub gesture
            refreshSlotTabsHighlight()
            refreshBandGridHighlight()
        }
    }

    private fun refreshSlotTabsHighlight() {
        for (i in 0..3) {
            val tv = slotTabViews[i] ?: continue
            val active = i == activeSlot
            tv.applyTabular(bold = active)
            tv.setTextColor(if (active) Palette.ACCENT else Palette.SECONDARY)
            tv.setBackgroundColor(if (active) Palette.SURFACE else Palette.BG)
        }
    }

    private fun sendPreampAsync() {
        markDirty()
        val s = slots[activeSlot]
        val pre = s.preampDb; val en = peqEnabled; val bal = s.balanceDb
        val sc = s.softClip; val ah = s.autoHeadroom; val xf = s.crossfeed
        Ks01Service.usbExec.execute { hid.setPreampDsp(pre, en, bal, sc, ah, xf) }
    }

    private fun sendBandAsync(idx: Int, band: PeqBand) {
        markDirty()
        val snap = band.copy()
        Ks01Service.usbExec.execute { hid.setPeqBand(idx, snap) }
    }

    private fun sendDacAsync() {
        markDirty()
        val f = dacFilter; val c2 = thdC2.toShort(); val c3 = thdC3.toShort()
        val dpll = dpllBw; val asb = antiStandby
        Ks01Service.usbExec.execute { hid.setDacAdvanced(f, c2, c3, dpll, asb) }
    }

    private fun sendVolCfgAsync() {
        markDirty()
        val vm = volMode; val mx = maxVol; val st = startupVol; val sr = softRamp
        Ks01Service.usbExec.execute { hid.setVolumeCfg(vm, mx, st, sr) }
    }

    private fun sendOledAsync() {
        markDirty()
        val en = oledEnabled; val to = oledTimeout; val br = oledBrightness
        val fl = oledFlip; val md = oledMode; val mq = oledMarquee
        Ks01Service.usbExec.execute { hid.setOledCfg(en, to, br, fl, md, mq) }
    }

    // ==================== TAB 0: EQ ====================

    private fun computeGraphHeightPx(): Int {
        // Reserve space so Header(96) + Tabs(48) + Slots(48) + Bands(96) + ParamRow(74) + TypeRow(48) + sysBars(64) = 474dp
        // Always shrink graph before shrinking 48dp touch targets.
        val screenDp = resources.displayMetrics.heightPixels / resources.displayMetrics.density
        val availForGraph = (screenDp - 486f).coerceIn(170f, 240f)
        return (availForGraph * resources.displayMetrics.density).roundToInt()
    }

    private fun renderEqTab() {
        val s = slots[activeSlot]

        // 1. PEQ toggle + 4 flat Preset slots (48dp)
        val topStrip = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            minimumHeight = dp(48)
        }
        val peqToggle = TextView(this).apply {
            text = if (peqEnabled) "PEQ ON" else "PEQ OFF"
            textSize = 12f
            letterSpacing = 0.06f
            applyTabular(bold = peqEnabled)
            setTextColor(if (peqEnabled) Palette.ACCENT else Palette.SECONDARY)
            gravity = Gravity.CENTER
            minWidth = dp(76)
            minimumHeight = dp(48)
            setPadding(dp(12), 0, dp(12), 0)
            setOnClickListener {
                peqEnabled = !peqEnabled
                sendPreampAsync()
                renderCurrentTab()
            }
        }
        topStrip.addView(peqToggle)
        topStrip.addView(makeHairline(vertical = true))

        shortSlotNames.forEachIndexed { idx, name ->
            val active = idx == activeSlot
            val slotTv = TextView(this).apply {
                text = name
                textSize = 11.5f
                letterSpacing = 0.05f
                gravity = Gravity.CENTER
                applyTabular(bold = active)
                setTextColor(if (active) Palette.ACCENT else Palette.SECONDARY)
                setBackgroundColor(if (active) Palette.SURFACE else Palette.BG)
                minimumHeight = dp(48)
                setOnClickListener {
                    if (activeSlot == idx) return@setOnClickListener
                    activeSlot = idx
                    markDirty()
                    renderCurrentTab()
                    Ks01Service.usbExec.execute {
                        hid.switchPresetSlot(idx)
                        pullFullStateFromDongle()
                        Ks01Service.refreshNotification()
                    }
                }
            }
            slotTabViews[idx] = slotTv
            topStrip.addView(slotTv, LinearLayout.LayoutParams(0, dp(48), 1f))
        }
        tabContent.addView(topStrip, LinearLayout.LayoutParams(MATCH_PARENT, dp(48)))
        tabContent.addView(makeHairline())

        // 2. Hero Edge-to-Edge Response Graph (drag node = Freq/Gain, pinch = Q, double-tap = 0 dB)
        val curve = EqCurveView(this).apply {
            bands = s.bands
            preampDb = s.preampDb
            peqEnabled = this@MainActivity.peqEnabled
            selectedBand = this@MainActivity.selectedBand
            onBandSelected = { idx ->
                selectedBand = idx
                refreshBandGridHighlight()
                refreshEqParamCells()
            }
            onBandDragged = { idx, band, finished ->
                if (protectSlots && activeSlot < 2) {
                    ensureEditableSlot()
                    this.bands = slots[activeSlot].bands
                    slots[activeSlot].bands[idx] = band.copy()
                }
                selectedBand = idx
                refreshBandGridHighlight()
                refreshEqParamCells()
                sendBandAsync(idx, slots[activeSlot].bands[idx])
                if (finished) refreshBandGridHighlight()
            }
        }
        eqView = curve
        tabContent.addView(curve, LinearLayout.LayoutParams(MATCH_PARENT, computeGraphHeightPx()))
        tabContent.addView(makeHairline())

        // 3. 2x5 Band Selector Grid (each cell >= 48dp tall & ~80dp wide!)
        for (rowIdx in 0..1) {
            val row = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL }
            for (colIdx in 0..4) {
                val bIdx = rowIdx * 5 + colIdx
                val cell = makeBandCell(bIdx)
                bandCellViews[bIdx] = cell
                row.addView(cell, LinearLayout.LayoutParams(0, dp(48), 1f))
                if (colIdx < 4) row.addView(makeHairline(vertical = true))
            }
            tabContent.addView(row, LinearLayout.LayoutParams(MATCH_PARENT, dp(48)))
            tabContent.addView(makeHairline())
        }

        // 4. Large Scrub / Tap-to-Type Parameter Row: GAIN | FREQ | Q (74dp)
        val paramRow = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL }

        val gCell = ScrubValueCell(this, "Gain").apply {
            onScrubDelta = { dx ->
                ensureEditableSlot()
                val cur = slots[activeSlot].bands[selectedBand]
                cur.gainDb = (((cur.gainDb + dx * 0.04f) * 10f).roundToInt() / 10f).coerceIn(-15f, 15f)
                onBandEditedLive()
            }
            onScrubEnd = { refreshBandGridHighlight() }
            onTap = {
                val cur = slots[activeSlot].bands[selectedBand]
                showNumericInputDialog("Band ${selectedBand + 1} Gain", "dB", cur.gainDb, -15f, 15f, 1) { v ->
                    ensureEditableSlot()
                    slots[activeSlot].bands[selectedBand].gainDb = v
                    onBandEditedLive()
                    refreshBandGridHighlight()
                }
            }
        }
        val fCell = ScrubValueCell(this, "Freq").apply {
            onScrubDelta = { dx ->
                ensureEditableSlot()
                val cur = slots[activeSlot].bands[selectedBand]
                val norm = (PeqDefaults.freqToNorm(cur.freqHz.toDouble()) + dx * 0.0018f).coerceIn(0f, 1f)
                cur.freqHz = PeqDefaults.normToFreq(norm).roundToInt().toFloat().coerceIn(20f, 20000f)
                onBandEditedLive()
            }
            onTap = {
                val cur = slots[activeSlot].bands[selectedBand]
                showNumericInputDialog("Band ${selectedBand + 1} Frequency", "Hz", cur.freqHz, 20f, 20000f, 0) { v ->
                    ensureEditableSlot()
                    slots[activeSlot].bands[selectedBand].freqHz = v
                    onBandEditedLive()
                }
            }
        }
        val qC = ScrubValueCell(this, "Q").apply {
            onScrubDelta = { dx ->
                ensureEditableSlot()
                val cur = slots[activeSlot].bands[selectedBand]
                val next = (cur.q * (1f + dx * 0.004f)).coerceIn(0.20f, 12.0f)
                cur.q = (next * 100f).roundToInt() / 100f
                onBandEditedLive()
            }
            onTap = {
                val cur = slots[activeSlot].bands[selectedBand]
                showNumericInputDialog("Band ${selectedBand + 1} Q Factor", "", cur.q, 0.20f, 12.0f, 2) { v ->
                    ensureEditableSlot()
                    slots[activeSlot].bands[selectedBand].q = v
                    onBandEditedLive()
                }
            }
        }
        gainCell = gCell; freqCell = fCell; qCell = qC

        paramRow.addView(gCell, LinearLayout.LayoutParams(0, dp(74), 1f))
        paramRow.addView(makeHairline(vertical = true))
        paramRow.addView(fCell, LinearLayout.LayoutParams(0, dp(74), 1f))
        paramRow.addView(makeHairline(vertical = true))
        paramRow.addView(qC, LinearLayout.LayoutParams(0, dp(74), 1f))
        tabContent.addView(paramRow, LinearLayout.LayoutParams(MATCH_PARENT, dp(74)))
        tabContent.addView(makeHairline())

        // 5. Filter Type (opens bottom sheet) + Zero Band (48dp)
        val typeRow = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL }
        val curBand = s.bands[selectedBand]
        val typeBtn = makeValueRow("Filter Type", curBand.type.label) {
            val b = slots[activeSlot].bands[selectedBand]
            val types = BandType.entries.map { it.label }.toTypedArray()
            showChoiceSheet("Band ${selectedBand + 1} Filter Type", types, b.type.id) { pos ->
                ensureEditableSlot()
                slots[activeSlot].bands[selectedBand].type = BandType.fromId(pos)
                sendBandAsync(selectedBand, slots[activeSlot].bands[selectedBand])
                renderCurrentTab()
            }
        }
        val zeroBtn = TextView(this).apply {
            text = "ZERO"
            textSize = 12f
            letterSpacing = 0.08f
            applyTabular()
            setTextColor(Palette.SECONDARY)
            gravity = Gravity.CENTER
            minWidth = dp(84)
            minimumHeight = dp(48)
            setOnClickListener {
                ensureEditableSlot()
                slots[activeSlot].bands[selectedBand].gainDb = 0f
                onBandEditedLive()
                refreshBandGridHighlight()
            }
        }
        typeRow.addView(typeBtn, LinearLayout.LayoutParams(0, dp(48), 1f))
        typeRow.addView(makeHairline(vertical = true))
        typeRow.addView(zeroBtn, LinearLayout.LayoutParams(dp(84), dp(48)))
        tabContent.addView(typeRow, LinearLayout.LayoutParams(MATCH_PARENT, dp(48)))
        tabContent.addView(makeHairline())

        refreshEqParamCells()

        // 6. Secondary DSP Section (below the fold, separated by spacing + hairline)
        tabContent.addView(makeSectionLabel("DSP"))
        tabContent.addView(makeHairline())

        val preC = ScrubValueCell(this, "Preamp", horizontalRow = true).apply {
            onScrubDelta = { dx ->
                ensureEditableSlot()
                val slot = slots[activeSlot]
                slot.preampDb = (((slot.preampDb + dx * 0.035f) * 10f).roundToInt() / 10f).coerceIn(-15f, 6f)
                eqView?.preampDb = slot.preampDb
                eqView?.invalidate()
                setValue("%+.1f dB".format(slot.preampDb))
                sendPreampAsync()
            }
            onTap = {
                val slot = slots[activeSlot]
                showNumericInputDialog("Preamp", "dB", slot.preampDb, -15f, 6f, 1) { v ->
                    ensureEditableSlot()
                    slots[activeSlot].preampDb = v
                    eqView?.preampDb = v
                    eqView?.invalidate()
                    setValue("%+.1f dB".format(v))
                    sendPreampAsync()
                }
            }
        }
        preC.setValue("%+.1f dB".format(s.preampDb))
        preampCell = preC
        tabContent.addView(preC)
        tabContent.addView(makeHairline())

        val balC = ScrubValueCell(this, "L/R Balance", horizontalRow = true).apply {
            onScrubDelta = { dx ->
                ensureEditableSlot()
                val slot = slots[activeSlot]
                slot.balanceDb = (((slot.balanceDb + dx * 0.08f) * 2f).roundToInt() / 2f).coerceIn(-30f, 30f)
                setValue("%+.1f dB".format(slot.balanceDb))
                sendPreampAsync()
            }
            onTap = {
                val slot = slots[activeSlot]
                showNumericInputDialog("L/R Balance", "dB", slot.balanceDb, -30f, 30f, 1) { v ->
                    ensureEditableSlot()
                    slots[activeSlot].balanceDb = v
                    setValue("%+.1f dB".format(v))
                    sendPreampAsync()
                }
            }
        }
        balC.setValue("%+.1f dB".format(s.balanceDb))
        balanceCell = balC
        tabContent.addView(balC)
        tabContent.addView(makeHairline())

        tabContent.addView(makeValueRow("Crossfeed", xfeedLabels.getOrElse(s.crossfeed) { "Off" }) {
            showChoiceSheet("Crossfeed", xfeedLabels, slots[activeSlot].crossfeed) { pos ->
                ensureEditableSlot()
                slots[activeSlot].crossfeed = pos
                sendPreampAsync()
                renderCurrentTab()
            }
        })
        tabContent.addView(makeHairline())

        tabContent.addView(makeSwitchRow("Auto-HR", s.autoHeadroom) { c ->
            ensureEditableSlot(); slots[activeSlot].autoHeadroom = c; sendPreampAsync()
        })
        tabContent.addView(makeHairline())

        tabContent.addView(makeSwitchRow("Soft Clip", s.softClip) { c ->
            ensureEditableSlot(); slots[activeSlot].softClip = c; sendPreampAsync()
        })
        tabContent.addView(makeHairline())

        // Exact preserved label "Protect Slots"
        tabContent.addView(makeSwitchRow("Protect Slots", protectSlots) { c ->
            protectSlots = c
        })
        tabContent.addView(makeHairline())
    }

    private fun makeBandCell(idx: Int): LinearLayout {
        val isSel = idx == selectedBand
        val b = slots[activeSlot].bands[idx]
        val isActive = b.type != BandType.BYPASS && abs(b.gainDb) >= 0.05f
        return LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            gravity = Gravity.CENTER_HORIZONTAL
            setBackgroundColor(if (isSel) Palette.SURFACE else Palette.BG)
            setOnClickListener {
                if (selectedBand != idx) {
                    selectedBand = idx
                    eqView?.selectedBand = idx
                    eqView?.invalidate()
                    renderCurrentTab()
                }
            }

            // Top active selection hairline bar (2dp #FFB000)
            addView(View(context).apply {
                tag = "topBar"
                setBackgroundColor(if (isSel) Palette.ACCENT else Color.TRANSPARENT)
            }, LinearLayout.LayoutParams(MATCH_PARENT, dp(2)))

            addView(TextView(context).apply {
                tag = "num"
                text = "${idx + 1}"
                textSize = 14f
                applyTabular(bold = isSel)
                gravity = Gravity.CENTER
                setTextColor(if (isSel) Palette.ACCENT else if (isActive) Palette.TEXT else Palette.SECONDARY)
            }, LinearLayout.LayoutParams(MATCH_PARENT, 0, 1f))

            // Subtle non-zero band indicator pip
            addView(View(context).apply {
                tag = "pip"
                setBackgroundColor(if (isActive) (if (isSel) Palette.ACCENT else Palette.SECONDARY) else Color.TRANSPARENT)
            }, LinearLayout.LayoutParams(dp(12), dp(2)).apply { bottomMargin = dp(5) })
        }
    }

    private fun refreshBandGridHighlight() {
        val s = slots[activeSlot]
        for (i in 0..9) {
            val cell = bandCellViews[i] as? LinearLayout ?: continue
            val isSel = i == selectedBand
            val b = s.bands[i]
            val isActive = b.type != BandType.BYPASS && abs(b.gainDb) >= 0.05f
            cell.setBackgroundColor(if (isSel) Palette.SURFACE else Palette.BG)
            cell.findViewWithTag<View>("topBar")?.setBackgroundColor(if (isSel) Palette.ACCENT else Color.TRANSPARENT)
            cell.findViewWithTag<TextView>("num")?.apply {
                applyTabular(bold = isSel)
                setTextColor(if (isSel) Palette.ACCENT else if (isActive) Palette.TEXT else Palette.SECONDARY)
            }
            cell.findViewWithTag<View>("pip")?.setBackgroundColor(
                if (isActive) (if (isSel) Palette.ACCENT else Palette.SECONDARY) else Color.TRANSPARENT
            )
        }
    }

    private fun refreshEqParamCells() {
        val b = slots[activeSlot].bands[selectedBand]
        gainCell?.setValue("%+.1f dB".format(b.gainDb))
        val freqStr = if (b.freqHz >= 1000f) "%.2fk".format(b.freqHz / 1000f) else "%.0f Hz".format(b.freqHz)
        freqCell?.setValue(freqStr)
        qCell?.setValue("%.2f".format(b.q))
    }

    private fun onBandEditedLive() {
        val cur = slots[activeSlot].bands[selectedBand]
        eqView?.bands = slots[activeSlot].bands
        eqView?.invalidate()
        refreshEqParamCells()
        sendBandAsync(selectedBand, cur)
    }

    // ==================== TAB 1: DAC & OLED ====================

    private fun renderDacOledTab() {
        // 1-tap optimal Android / Apple Music row
        tabContent.addView(makeValueRow("Android / Apple Music Preset", "Apply", accentValue = true) {
            volMode = 1
            dacFilter = 4
            antiStandby = true
            softRamp = true
            sendVolCfgAsync()
            sendDacAsync()
            renderCurrentTab()
            Toast.makeText(this, "Independent HW + Slow Min Phase applied", Toast.LENGTH_SHORT).show()
        })
        tabContent.addView(makeHairline())

        // VOLUME
        tabContent.addView(makeSectionLabel("Volume"))
        tabContent.addView(makeHairline())

        tabContent.addView(makeValueRow("Volume Mode", volModeNames.getOrElse(volMode) { "Independent HW" }) {
            showChoiceSheet("Volume Mode", volModeNames, volMode) { pos ->
                volMode = pos; sendVolCfgAsync(); renderCurrentTab()
            }
        })
        tabContent.addView(makeHairline())

        tabContent.addView(makeValueRow("Max Volume", "$maxVol%") {
            showRangeSheet("Max Volume", maxVol, 10, 100, { "$it%" }) { v ->
                maxVol = v; updateVolumeRow(); sendVolCfgAsync(); renderCurrentTab()
            }
        })
        tabContent.addView(makeHairline())

        tabContent.addView(makeValueRow("Startup Volume", "$startupVol%") {
            showRangeSheet("Startup Volume", startupVol, 0, maxVol, { "$it%" }) { v ->
                startupVol = v; sendVolCfgAsync(); renderCurrentTab()
            }
        })
        tabContent.addView(makeHairline())

        tabContent.addView(makeSwitchRow("Soft Volume Ramp", softRamp) { c ->
            softRamp = c; sendVolCfgAsync()
        })
        tabContent.addView(makeHairline())

        // DAC
        tabContent.addView(makeSectionLabel("ES9038Q2M DAC"))
        tabContent.addView(makeHairline())

        tabContent.addView(makeValueRow("Digital Filter", filterNames.getOrElse(dacFilter) { "Slow Min Phase (Warm)" }) {
            showChoiceSheet("Digital Filter", filterNames, dacFilter) { pos ->
                dacFilter = pos; sendDacAsync(); renderCurrentTab()
            }
        })
        tabContent.addView(makeHairline())

        tabContent.addView(makeValueRow("DPLL Bandwidth", "$dpllBw") {
            showRangeSheet("DPLL Bandwidth", dpllBw, 0, 15, { "$it" }) { v ->
                dpllBw = v; sendDacAsync(); renderCurrentTab()
            }
        })
        tabContent.addView(makeHairline())

        tabContent.addView(makeSwitchRow("Anti-Standby", antiStandby) { c ->
            antiStandby = c; sendDacAsync()
        })
        tabContent.addView(makeHairline())

        // OLED
        tabContent.addView(makeSectionLabel("OLED Display"))
        tabContent.addView(makeHairline())

        // 2x3 Live-State Miniature OLED Previews
        val previewWrap = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(dp(12), dp(10), dp(12), dp(6))
        }
        val live = buildOledLiveState()
        for (r in 0..1) {
            val row = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL }
            for (c in 0..2) {
                val idx = r * 3 + c
                val tile = OledPreviewTile(this, idx, oledModes[idx]).apply {
                    bind(live, idx == oledMode)
                    setOnClickListener {
                        oledMode = idx
                        oledEnabled = true
                        sendOledAsync()
                        refreshOledPreviewTiles()
                    }
                }
                oledTiles[idx] = tile
                row.addView(tile, LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f).apply {
                    if (c < 2) rightMargin = dp(8)
                })
            }
            previewWrap.addView(row, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { bottomMargin = dp(8) })
        }
        tabContent.addView(previewWrap)
        tabContent.addView(makeHairline())

        tabContent.addView(makeSwitchRow("OLED Power", oledEnabled) { c ->
            oledEnabled = c; sendOledAsync()
        })
        tabContent.addView(makeHairline())

        tabContent.addView(makeValueRow("Scroll Speed", marqueeSpeeds.getOrElse(oledMarquee) { "Slow (Smooth)" }) {
            showChoiceSheet("Scroll Speed", marqueeSpeeds, oledMarquee) { pos ->
                oledMarquee = pos; sendOledAsync(); renderCurrentTab()
            }
        })
        tabContent.addView(makeHairline())

        tabContent.addView(makeValueRow("Brightness", "$oledBrightness / 255") {
            showRangeSheet("Brightness", oledBrightness, 10, 255, { "$it / 255" }) { v ->
                oledBrightness = v; sendOledAsync(); renderCurrentTab()
            }
        })
        tabContent.addView(makeHairline())

        tabContent.addView(makeValueRow("Timeout", if (oledTimeout == 0) "Never" else "${oledTimeout}s") {
            showRangeSheet("OLED Timeout", oledTimeout, 0, 120, { if (it == 0) "Never" else "${it}s" }) { v ->
                oledTimeout = v; sendOledAsync(); renderCurrentTab()
            }
        })
        tabContent.addView(makeHairline())

        tabContent.addView(makeSwitchRow("Flip 180", oledFlip) { c ->
            oledFlip = c; sendOledAsync()
        })
        tabContent.addView(makeHairline())
    }

    // ==================== TAB 2: BUTTONS ====================

    private fun renderButtonsTab() {
        tabContent.addView(makeSectionLabel("Quick Presets"))
        tabContent.addView(makeHairline())

        val presets = listOf(
            "Default" to intArrayOf(1, 4, 6, 2, 5, 3, 9, 10),
            "Media" to intArrayOf(1, 4, 1, 2, 5, 2, 3, 7),
            "Pure Audio" to intArrayOf(1, 6, 8, 2, 11, 12, 9, 13)
        )
        val pRow = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL }
        presets.forEachIndexed { idx, (name, map) ->
            val matched = btnMap.contentEquals(map)
            val tv = TextView(this).apply {
                text = name
                textSize = 13f
                applyTabular(bold = matched)
                gravity = Gravity.CENTER
                minimumHeight = dp(48)
                setBackgroundColor(if (matched) Palette.SURFACE else Palette.BG)
                setTextColor(if (matched) Palette.ACCENT else Palette.TEXT)
                setOnClickListener {
                    map.copyInto(btnMap)
                    markDirty()
                    val snap = btnMap.copyOf()
                    Ks01Service.usbExec.execute { hid.setButtonMap(snap) }
                    renderCurrentTab()
                }
            }
            pRow.addView(tv, LinearLayout.LayoutParams(0, dp(48), 1f))
            if (idx < presets.lastIndex) pRow.addView(makeHairline(vertical = true))
        }
        tabContent.addView(pRow, LinearLayout.LayoutParams(MATCH_PARENT, dp(48)))
        tabContent.addView(makeHairline())

        // Gesture Matrix: Columns = RIGHT | LEFT | BOTH, Rows = SINGLE | DOUBLE | LONG
        tabContent.addView(makeSectionLabel("Gesture Matrix"))
        tabContent.addView(makeHairline())

        val colHeader = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            setBackgroundColor(Palette.SURFACE)
        }
        val headers = arrayOf("", "RIGHT", "LEFT", "BOTH")
        val weights = floatArrayOf(0.75f, 1f, 1f, 1f)
        headers.forEachIndexed { c, h ->
            colHeader.addView(TextView(this).apply {
                text = h
                textSize = 10.5f
                letterSpacing = 0.08f
                typeface = Typeface.create("sans-serif-medium", Typeface.NORMAL)
                setTextColor(Palette.SECONDARY)
                gravity = Gravity.CENTER
                minimumHeight = dp(38)
            }, LinearLayout.LayoutParams(0, dp(38), weights[c]))
            if (c < 3) colHeader.addView(makeHairline(vertical = true))
        }
        tabContent.addView(colHeader, LinearLayout.LayoutParams(MATCH_PARENT, dp(38)))
        tabContent.addView(makeHairline())

        // Mapping indices into btnMap[0..7]:
        // 0:Right Single, 1:Right Double, 2:Right Long, 3:Left Single, 4:Left Double, 5:Left Long, 6:Both Short, 7:Both Long
        val matrix = arrayOf(
            "SINGLE" to intArrayOf(0, 3, 6),
            "DOUBLE" to intArrayOf(1, 4, -1), // Both has no double press
            "LONG"   to intArrayOf(2, 5, 7)
        )
        val colNames = arrayOf("Right", "Left", "Both")

        for ((gesture, indices) in matrix) {
            val row = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL }
            row.addView(TextView(this).apply {
                text = gesture
                textSize = 10.5f
                letterSpacing = 0.07f
                typeface = Typeface.create("sans-serif-medium", Typeface.NORMAL)
                setTextColor(Palette.SECONDARY)
                gravity = Gravity.CENTER
                setBackgroundColor(Palette.SURFACE)
            }, LinearLayout.LayoutParams(0, dp(58), weights[0]))
            row.addView(makeHairline(vertical = true))

            for (c in 0..2) {
                val mapIdx = indices[c]
                val cell = TextView(this).apply {
                    gravity = Gravity.CENTER
                    setPadding(dp(6), dp(6), dp(6), dp(6))
                    maxLines = 2
                    ellipsize = TextUtils.TruncateAt.END
                    if (mapIdx < 0) {
                        text = "--"
                        textSize = 12f
                        setTextColor(Palette.MUTED_DIM)
                        setBackgroundColor(Palette.BG)
                    } else {
                        val act = btnMap[mapIdx].coerceIn(0, btnActions.lastIndex)
                        text = btnActions[act]
                        textSize = 12f
                        applyTabular()
                        setTextColor(if (act == 0) Palette.SECONDARY else Palette.TEXT)
                        setBackgroundColor(Palette.BG)
                        setOnClickListener {
                            val title = "${colNames[c]} ${gesture.lowercase().replaceFirstChar { it.uppercase() }}"
                            showChoiceSheet(title, btnActions, btnMap[mapIdx]) { pos ->
                                btnMap[mapIdx] = pos
                                markDirty()
                                val snap = btnMap.copyOf()
                                Ks01Service.usbExec.execute { hid.setButtonMap(snap) }
                                renderCurrentTab()
                            }
                        }
                    }
                }
                row.addView(cell, LinearLayout.LayoutParams(0, dp(58), weights[c + 1]))
                if (c < 2) row.addView(makeHairline(vertical = true))
            }
            tabContent.addView(row, LinearLayout.LayoutParams(MATCH_PARENT, dp(58)))
            tabContent.addView(makeHairline())
        }
    }
}
