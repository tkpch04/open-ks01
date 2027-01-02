// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026-2027 Timothy Kenneth (tkpch04)
package org.openks01.companion

import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.hardware.usb.UsbConstants
import android.hardware.usb.UsbDevice
import android.hardware.usb.UsbDeviceConnection
import android.hardware.usb.UsbEndpoint
import android.hardware.usb.UsbInterface
import android.hardware.usb.UsbManager
import android.os.Build
import java.nio.ByteBuffer
import java.nio.ByteOrder

data class DeviceStatus(
    val sampleRateHz: Long,
    val isDsd: Boolean,
    val isMuted: Boolean,
    val peqEnabled: Boolean,
    val preampDb: Float,
    val balanceDb: Float,
    val softClip: Boolean,
    val dacFilter: Int,
    val volMode: Int,
    val maxVolPct: Int,
    val startupVolPct: Int,
    val oledEnabled: Boolean,
    val oledTimeoutSec: Int,
    val oledBrightness: Int,
    val oledFlip180: Boolean,
    val activeSlot: Int,
    val dpllBw: Int,
    val antiStandby: Boolean,
    val softRamp: Boolean,
    val dacChipId: Int,
    val tempC: Int,
    val oledMode: Int,
    val oledMarqueeSpeed: Int,
    val btnMap: IntArray,
    val autoHeadroom: Boolean,
    val crossfeed: Int,
    val volPct: Int,
    val autoTrimDb: Float?,
    val usbRxFrames: Long? = null,
    val underrunCount: Long? = null
)

data class ExtStatus(
    val fwVersion: Int,
    val slotCount: Int,
    val bandCount: Int,
    val stereoWidthPct: Int,
    val loudnessPct: Int,
    val rateProfileEn: Boolean,
    val profFilter: IntArray,
    val profDpll: IntArray,
    val activeSlotName: String,
    val thermalFlags: Int = 0,
    val bitDepth: Int = 32,
    val levelValid: Boolean = false,
    val levelDsd: Boolean = false,
    val levelPeakL: Float = 0f,
    val levelPeakR: Float = 0f
)

class Ks01UsbHid(private val context: Context) {
    companion object {
        const val ACTION_USB_PERMISSION = "org.openks01.companion.USB_PERMISSION"
        private const val OPENKS01_VID = 0x1209
        private const val OPENKS01_PID = 0x4B53
        private const val STOCK_VID = 0x20B1
        private const val STOCK_PID = 0x0008
        private const val REPORT_ID = 0x01

        @Volatile private var instance: Ks01UsbHid? = null
        fun shared(context: Context): Ks01UsbHid =
            instance ?: synchronized(this) {
                instance ?: Ks01UsbHid(context.applicationContext).also { instance = it }
            }

        const val CMD_GET_STATUS = 0x01
        const val CMD_SET_PEQ_BAND = 0x02
        const val CMD_GET_PEQ_BAND = 0x03
        const val CMD_SET_PREAMP_DSP = 0x04
        const val CMD_SET_DAC_ADVANCED = 0x05
        const val CMD_SET_VOLUME_CFG = 0x06
        const val CMD_SET_OLED_CFG = 0x07
        const val CMD_SAVE_TO_FLASH = 0x08
        const val CMD_SWITCH_PRESET_SLOT = 0x09
        const val CMD_SET_BUTTON_MAP = 0x0A
        const val CMD_FACTORY_RESET = 0x0B
        const val CMD_SET_NOW_PLAYING = 0x0C
        const val CMD_SET_HW_VOLUME = 0x0D
        const val CMD_GET_EXT_STATUS = 0x0E
        const val CMD_SET_EXT_DSP = 0x0F
        const val CMD_SET_SLOT_NAME = 0x10
    }

    private val usbManager = context.getSystemService(Context.USB_SERVICE) as UsbManager
    private var connection: UsbDeviceConnection? = null
    private var hidInterface: UsbInterface? = null
    private var inEndpoint: UsbEndpoint? = null
    var connectedName: String? = null
        private set

    val isConnected: Boolean get() = connection != null && hidInterface != null

    fun findDevice(): UsbDevice? {
        return usbManager.deviceList.values.firstOrNull { d ->
            (d.vendorId == OPENKS01_VID && d.productId == OPENKS01_PID) ||
                (d.vendorId == STOCK_VID && d.productId == STOCK_PID)
        }
    }

    @Synchronized
    fun tryConnect(requestPermissionIfNeeded: Boolean = true): String {
        val dev = findDevice() ?: run {
            disconnect()
            return "No OpenKS01 USB device found"
        }
        if (isConnected) return "Connected to ${connectedName ?: "OpenKS01"}"
        if (!usbManager.hasPermission(dev)) {
            if (requestPermissionIfNeeded) {
                val flags = PendingIntent.FLAG_UPDATE_CURRENT or if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
                    PendingIntent.FLAG_MUTABLE
                } else 0
                val permIntent = Intent(ACTION_USB_PERMISSION).setPackage(context.packageName)
                val pi = PendingIntent.getBroadcast(context, 0, permIntent, flags)
                usbManager.requestPermission(dev, pi)
                return "Requesting USB permission..."
            }
            return "USB permission required"
        }
        return openDevice(dev)
    }

    @Synchronized
    fun openDevice(dev: UsbDevice): String {
        disconnect()
        // Claim ONLY Vendor Control HID (interface #2, 64B IN) so Apple Music / Poweramp / Android keep USB Audio!
        var chosenIf: UsbInterface? = null
        var chosenEp: UsbEndpoint? = null
        for (i in 0 until dev.interfaceCount) {
            val iface = dev.getInterface(i)
            if (iface.interfaceClass != UsbConstants.USB_CLASS_HID) continue
            for (e in 0 until iface.endpointCount) {
                val ep = iface.getEndpoint(e)
                if (ep.direction == UsbConstants.USB_DIR_IN && ep.maxPacketSize == 64) {
                    chosenIf = iface
                    chosenEp = ep
                    break
                }
            }
            if (chosenIf != null && iface.id == 2) break
        }
        val iface = chosenIf ?: return "Vendor HID interface (64B) not found"
        val conn = usbManager.openDevice(dev) ?: return "Failed to open USB device"
        if (!conn.claimInterface(iface, true)) {
            conn.close()
            return "Could not claim HID interface #${iface.id}"
        }
        connection = conn
        hidInterface = iface
        inEndpoint = chosenEp
        connectedName = "${dev.productName ?: "OpenKS01"} (${"%04X:%04X".format(dev.vendorId, dev.productId)})"
        return "Connected to $connectedName"
    }

    @Synchronized
    fun rebootToBootloader(): Boolean {
        val p = ByteArray(63)
        p[0] = 0x7F.toByte()
        p[1] = 0xDE.toByte()
        p[2] = 0xAD.toByte()
        p[3] = 0xBE.toByte()
        p[4] = 0xEF.toByte()
        return sendReport(p)
    }

    fun disconnect() {
        try {
            hidInterface?.let { connection?.releaseInterface(it) }
            connection?.close()
        } catch (_: Exception) {
        }
        connection = null
        hidInterface = null
        inEndpoint = null
        connectedName = null
    }

    @Synchronized
    private fun sendReport(payload: ByteArray): Boolean {
        if (!isConnected) tryConnect(requestPermissionIfNeeded = false)
        repeat(2) { attempt ->
            val conn = connection ?: return false
            val iface = hidInterface ?: return false
            val pkt = ByteArray(64)
            pkt[0] = REPORT_ID.toByte()
            payload.copyInto(pkt, destinationOffset = 1, endIndex = minOf(payload.size, 63))
            val rc = conn.controlTransfer(0x21, 0x09, 0x0200 or REPORT_ID, iface.id, pkt, pkt.size, 300)
            if (rc >= 0) return true
            disconnect()
            if (attempt == 0) tryConnect(requestPermissionIfNeeded = false)
        }
        return false
    }

    @Synchronized
    private fun sendAndAck(payload: ByteArray): Boolean {
        if (!sendReport(payload)) return false
        val cmd = payload[0].toInt() and 0xFF
        readMatchingReply(cmd, 150)
        return true
    }

    @Synchronized
    private fun readMatchingReply(expectedCmd: Int, timeoutMs: Int = 250): ByteArray? {
        val conn = connection ?: return null
        val ep = inEndpoint ?: return null
        val buf = ByteArray(64)
        repeat(4) {
            val n = conn.bulkTransfer(ep, buf, buf.size, timeoutMs)
            if (n < 10) return null
            val off = if (buf[0].toInt() == REPORT_ID) 1 else 0
            if ((buf[off].toInt() and 0xFF) == expectedCmd && buf[off + 1].toInt() == 0) {
                return buf.copyOfRange(off, minOf(n, buf.size))
            }
        }
        return null
    }

    @Synchronized
    fun getStatus(): DeviceStatus? {
        val p = ByteArray(63)
        p[0] = CMD_GET_STATUS.toByte()
        if (!sendReport(p)) return null
        val r = readMatchingReply(CMD_GET_STATUS, 300) ?: return null
        if (r.size < 52) return null

        val bb = ByteBuffer.wrap(r).order(ByteOrder.LITTLE_ENDIAN)
        val fs = bb.getInt(2).toLong() and 0xFFFFFFFFL
        val peqOn = r[6].toInt() != 0
        val preampDb = (bb.getShort(7).toInt() / 10f).coerceIn(-15f, 6f)
        val filter = (r[9].toInt() and 0xFF).coerceIn(0, 6)
        val volMode = r[10].toInt() and 0x81
        val maxVol = (r[11].toInt() and 0xFF).coerceIn(10, 100)
        val startVol = (r[12].toInt() and 0xFF).coerceIn(0, 100)
        val oledOn = r[13].toInt() != 0
        val oledTimeout = (r[14].toInt() and 0xFF).coerceIn(0, 120)
        val oledBright = (r[15].toInt() and 0xFF).coerceIn(10, 255)
        val oledFlip = r[16].toInt() != 0
        val slot = (r[17].toInt() and 0xFF).coerceIn(0, PeqDefaults.NUM_SLOTS - 1)
        val dpll = (r[18].toInt() and 0xFF).coerceIn(0, 15)
        val antiStby = r[19].toInt() != 0
        val balanceDb = (bb.getShort(20).toInt() / 10f).coerceIn(-30f, 30f)
        val softClip = r[22].toInt() != 0
        val softRamp = r[23].toInt() != 0
        val chipId = r[24].toInt() and 0xFF
        val tempC = r[26].toInt().coerceIn(0, 120)
        val volPct = (r[27].toInt() and 0xFF).coerceIn(0, 100)
        val lastAtten = r[40].toInt() and 0xFF
        val oledMode = (r[51].toInt() and 0x0F).coerceIn(0, 8)
        val marquee = ((r[51].toInt() ushr 4) and 0x07).coerceIn(0, 4)

        val btnMap = intArrayOf(1, 4, 6, 2, 5, 3, 9, 10)
        if (r.size >= 60) {
            for (i in 0..7) btnMap[i] = r[52 + i].toInt() and 0xFF
        }
        val autoHr = if (r.size >= 62) r[60].toInt() != 0 else false
        val flags61 = if (r.size >= 62) r[61].toInt() and 0xFF else 0
        val xfeed = (flags61 and 0x03).coerceIn(0, 3)
        val isMuted = ((flags61 and 0x40) != 0) || (lastAtten == 0xFF)
        val isDsd = (flags61 and 0x80) != 0
        val autoTrimDb = if (r.size >= 63) -(r[62].toInt() and 0xFF) / 10f else null

        return DeviceStatus(
            sampleRateHz = fs,
            isDsd = isDsd,
            isMuted = isMuted,
            peqEnabled = peqOn,
            preampDb = preampDb,
            balanceDb = balanceDb,
            softClip = softClip,
            dacFilter = filter,
            volMode = volMode,
            maxVolPct = maxVol,
            startupVolPct = startVol,
            oledEnabled = oledOn,
            oledTimeoutSec = oledTimeout,
            oledBrightness = oledBright,
            oledFlip180 = oledFlip,
            activeSlot = slot,
            dpllBw = dpll,
            antiStandby = antiStby,
            softRamp = softRamp,
            dacChipId = chipId,
            tempC = tempC,
            oledMode = oledMode,
            oledMarqueeSpeed = marquee,
            btnMap = btnMap,
            autoHeadroom = autoHr,
            crossfeed = xfeed,
            volPct = volPct,
            autoTrimDb = autoTrimDb,
            usbRxFrames = if (r.size >= 32) bb.getInt(28).toLong() and 0xFFFFFFFFL else null,
            underrunCount = if (r.size >= 49) bb.getInt(45).toLong() and 0xFFFFFFFFL else null
        )
    }

    @Synchronized
    fun getExtStatus(): ExtStatus? {
        val p = ByteArray(63)
        p[0] = CMD_GET_EXT_STATUS.toByte()
        if (!sendReport(p)) return null
        val r = readMatchingReply(CMD_GET_EXT_STATUS, 220) ?: return null
        if (r.size < 32) return null
        val pf = intArrayOf(
            (r[9].toInt() and 0xFF).coerceIn(0, 6),
            (r[10].toInt() and 0xFF).coerceIn(0, 6),
            (r[11].toInt() and 0xFF).coerceIn(0, 6)
        )
        val pd = intArrayOf(
            (r[12].toInt() and 0xFF).coerceIn(0, 15),
            (r[13].toInt() and 0xFF).coerceIn(0, 15),
            (r[14].toInt() and 0xFF).coerceIn(0, 15)
        )
        val rawName = r.copyOfRange(16, 32)
        val endIdx = rawName.indexOf(0.toByte()).let { if (it < 0) rawName.size else it }
        val name = String(rawName, 0, endIdx, Charsets.US_ASCII).trim()
        val fwVer = r[2].toInt() and 0xFF
        val thermFlags = if (fwVer >= 49 && r.size >= 47) (r[46].toInt() and 0xFF) else 0
        val bitDepth = if (fwVer >= 51 && r.size >= 53) {
            when (val bd = r[52].toInt() and 0xFF) {
                1, 16, 24, 32 -> bd
                else -> 32
            }
        } else 32
        val lvlFlags = if (r.size >= 52) (r[51].toInt() and 0xFF) else 0
        val lvlValid = (lvlFlags and 0x01) != 0
        val lvlDsd = lvlValid && (lvlFlags and 0x02) != 0
        val lvlL = if (lvlValid && !lvlDsd) (((r[47].toInt() and 0xFF) or ((r[48].toInt() and 0xFF) shl 8)) / 65535f) else 0f
        val lvlR = if (lvlValid && !lvlDsd) (((r[49].toInt() and 0xFF) or ((r[50].toInt() and 0xFF) shl 8)) / 65535f) else 0f
        return ExtStatus(
            fwVersion = fwVer,
            slotCount = (r[3].toInt() and 0xFF).coerceAtLeast(4),
            bandCount = (r[4].toInt() and 0xFF).coerceAtLeast(10),
            stereoWidthPct = (r[6].toInt() and 0xFF).coerceIn(0, 200),
            loudnessPct = (r[7].toInt() and 0xFF).coerceIn(0, 100),
            rateProfileEn = r[8].toInt() != 0,
            profFilter = pf,
            profDpll = pd,
            activeSlotName = name,
            thermalFlags = thermFlags,
            bitDepth = bitDepth,
            levelValid = lvlValid,
            levelDsd = lvlDsd,
            levelPeakL = lvlL,
            levelPeakR = lvlR
        )
    }

    @Synchronized
    fun setExtDsp(widthPct: Int, loudnessPct: Int, rateProfEn: Boolean, profFilter: IntArray, profDpll: IntArray): Boolean {
        val p = ByteArray(63)
        p[0] = CMD_SET_EXT_DSP.toByte()
        p[1] = widthPct.coerceIn(0, 200).toByte()
        p[2] = loudnessPct.coerceIn(0, 100).toByte()
        p[3] = if (rateProfEn) 1 else 0
        for (t in 0..2) {
            p[4 + t] = profFilter.getOrElse(t) { 1 }.coerceIn(0, 6).toByte()
            p[7 + t] = profDpll.getOrElse(t) { 5 }.coerceIn(0, 15).toByte()
        }
        return sendReport(p)
    }

    @Synchronized
    fun setSlotName(slot: Int, name: String): Boolean {
        val p = ByteArray(63)
        p[0] = CMD_SET_SLOT_NAME.toByte()
        p[1] = slot.coerceIn(0, PeqDefaults.NUM_SLOTS - 1).toByte()
        val clean = name.trim().take(15)
        for (i in clean.indices) {
            val c = clean[i].code
            p[2 + i] = if (c in 0x20..0x7E) c.toByte() else 0x20.toByte()
        }
        return sendReport(p)
    }

    @Synchronized
    fun getPeqBand(idx: Int): PeqBand? {
        if (idx !in 0 until PeqDefaults.NUM_BANDS) return null
        val p = ByteArray(63)
        p[0] = CMD_GET_PEQ_BAND.toByte()
        p[1] = idx.toByte()
        if (!sendReport(p)) return null
        val r = readMatchingReply(CMD_GET_PEQ_BAND, 200) ?: return null
        if (r.size < 10) return null
        val bb = ByteBuffer.wrap(r).order(ByteOrder.LITTLE_ENDIAN)
        val type = BandType.fromId(r[3].toInt() and 0xFF)
        val freq = (bb.getShort(4).toInt() and 0xFFFF).toFloat().coerceIn(20f, 20000f)
        val gain = (bb.getShort(6).toInt() / 10f).coerceIn(-15f, 15f)
        val q = ((bb.getShort(8).toInt() and 0xFFFF) / 100f).coerceIn(0.2f, 12f)
        val ch = if (r.size >= 11) (r[10].toInt() and 0xFF).coerceIn(0, 2) else 0
        return PeqBand(type, freq, gain, q, ch)
    }

    @Synchronized
    fun setPeqBand(idx: Int, band: PeqBand): Boolean {
        val p = ByteArray(63)
        val bb = ByteBuffer.wrap(p).order(ByteOrder.LITTLE_ENDIAN)
        p[0] = CMD_SET_PEQ_BAND.toByte()
        p[1] = idx.toByte()
        p[2] = band.type.id.toByte()
        bb.putShort(3, band.freqHz.toInt().coerceIn(20, 20000).toShort())
        bb.putShort(5, (band.gainDb * 10f).toInt().toShort())
        bb.putShort(7, (band.q * 100f).toInt().coerceIn(20, 1200).toShort())
        p[9] = band.ch.coerceIn(0, 2).toByte()
        return sendReport(p)
    }

    @Synchronized
    fun setPreampDsp(
        preampDb: Float,
        enabled: Boolean,
        balanceDb: Float,
        softClip: Boolean,
        autoHeadroom: Boolean,
        crossfeed: Int
    ): Boolean {
        val p = ByteArray(63)
        val bb = ByteBuffer.wrap(p).order(ByteOrder.LITTLE_ENDIAN)
        p[0] = CMD_SET_PREAMP_DSP.toByte()
        bb.putShort(1, (preampDb * 10f).toInt().toShort())
        p[3] = if (enabled) 1 else 0
        bb.putShort(4, (balanceDb * 10f).toInt().toShort())
        p[6] = if (softClip) 1 else 0
        p[7] = if (autoHeadroom) 1 else 0
        p[8] = crossfeed.coerceIn(0, 3).toByte()
        return sendReport(p)
    }

    @Synchronized
    fun setDacAdvanced(filterIdx: Int, thdC2: Short, thdC3: Short, dpllBw: Int, antiStandby: Boolean): Boolean {
        val p = ByteArray(63)
        val bb = ByteBuffer.wrap(p).order(ByteOrder.LITTLE_ENDIAN)
        p[0] = CMD_SET_DAC_ADVANCED.toByte()
        p[1] = filterIdx.coerceIn(0, 6).toByte()
        bb.putShort(2, thdC2)
        bb.putShort(4, thdC3)
        p[6] = dpllBw.coerceIn(0, 15).toByte()
        p[7] = if (antiStandby) 1 else 0
        return sendAndAck(p)
    }

    @Synchronized
    fun setVolumeCfg(volMode: Int, maxVolPct: Int, startupVolPct: Int, softRamp: Boolean): Boolean {
        val p = ByteArray(63)
        p[0] = CMD_SET_VOLUME_CFG.toByte()
        p[1] = (volMode and 0x81).toByte()
        p[2] = maxVolPct.coerceIn(10, 100).toByte()
        p[3] = startupVolPct.coerceIn(0, maxVolPct).toByte()
        p[4] = if (softRamp) 1 else 0
        return sendAndAck(p)
    }

    @Synchronized
    fun setHwVolume(volPct: Int, muteArg: Int = 2): Boolean {
        val p = ByteArray(63)
        p[0] = CMD_SET_HW_VOLUME.toByte()
        p[1] = volPct.coerceIn(0, 100).toByte()
        p[2] = muteArg.coerceIn(0, 2).toByte()
        return sendReport(p)
    }

    @Synchronized
    fun setOledCfg(enabled: Boolean, timeoutSec: Int, brightness: Int, flip180: Boolean, mode: Int, marqueeSpeed: Int): Boolean {
        val p = ByteArray(63)
        p[0] = CMD_SET_OLED_CFG.toByte()
        p[1] = if (enabled) 1 else 0
        p[2] = timeoutSec.coerceIn(0, 120).toByte()
        p[3] = brightness.coerceIn(10, 255).toByte()
        p[4] = if (flip180) 1 else 0
        p[5] = mode.coerceIn(0, 8).toByte()
        p[6] = marqueeSpeed.coerceIn(0, 4).toByte()
        return sendAndAck(p)
    }

    @Synchronized
    fun switchPresetSlot(slot: Int): Boolean {
        val p = ByteArray(63)
        p[0] = CMD_SWITCH_PRESET_SLOT.toByte()
        p[1] = slot.coerceIn(0, PeqDefaults.NUM_SLOTS - 1).toByte()
        return sendAndAck(p)
    }

    @Synchronized
    fun setButtonMap(map: IntArray): Boolean {
        val p = ByteArray(63)
        p[0] = CMD_SET_BUTTON_MAP.toByte()
        for (i in 0..7) p[1 + i] = map[i].toByte()
        return sendAndAck(p)
    }

    @Synchronized
    fun saveToFlash(): Boolean {
        val p = ByteArray(63)
        p[0] = CMD_SAVE_TO_FLASH.toByte()
        return sendAndAck(p)
    }

    @Synchronized
    fun factoryReset(): Boolean {
        val p = ByteArray(63)
        p[0] = CMD_FACTORY_RESET.toByte()
        return sendReport(p)
    }

    @Synchronized
    fun setNowPlaying(text: String): Boolean {
        val p = ByteArray(63)
        p[0] = CMD_SET_NOW_PLAYING.toByte()
        val clean = text.take(61)
        for (i in clean.indices) {
            val c = clean[i].code
            p[1 + i] = if (c in 0x20..0x7E) c.toByte() else 0x20.toByte()
        }
        return sendReport(p)
    }

    @Synchronized
    fun uploadCustomArt(frames: List<ByteArray>, fps: Int, screensaverSec: Int): Boolean {
        if (frames.isEmpty() || frames.size > 15) return false
        for (fi in frames.indices) {
            val frame = frames[fi]
            if (frame.size != 512) return false
            var off = 0
            var ci = 0
            while (off < 512) {
                val len = minOf(58, 512 - off)
                val p = ByteArray(63)
                p[0] = 0x12.toByte()
                p[1] = fi.toByte()
                p[2] = ci.toByte()
                p[3] = len.toByte()
                System.arraycopy(frame, off, p, 4, len)
                if (!sendAndAck(p)) return false
                off += len
                ci++
            }
        }
        val commit = ByteArray(63)
        commit[0] = 0x13.toByte()
        commit[1] = frames.size.toByte()
        commit[2] = fps.coerceIn(1, 15).toByte()
        commit[3] = screensaverSec.coerceIn(0, 120).toByte()
        return sendAndAck(commit)
    }

    @Synchronized
    fun clearCustomArt(): Boolean {
        val commit = ByteArray(63)
        commit[0] = 0x13.toByte()
        commit[1] = 0
        commit[2] = 6
        commit[3] = 0
        return sendAndAck(commit)
    }

    @Synchronized
    fun setTimeNow(): Boolean {
        val cal = java.util.Calendar.getInstance()
        val p = ByteArray(63)
        p[0] = 0x14.toByte()
        p[1] = cal.get(java.util.Calendar.HOUR_OF_DAY).coerceIn(0, 23).toByte()
        p[2] = cal.get(java.util.Calendar.MINUTE).coerceIn(0, 59).toByte()
        p[3] = cal.get(java.util.Calendar.SECOND).coerceIn(0, 59).toByte()
        return sendAndAck(p)
    }

    @Synchronized
    internal fun setWidgets(widgets: List<WidgetSlot>): Boolean {
        val p = ByteArray(63)
        p[0] = 0x15.toByte()
        val cnt = widgets.size.coerceAtMost(8)
        p[1] = cnt.toByte()
        for (i in 0 until cnt) {
            val w = widgets[i]
            val off = 2 + i * 4
            p[off] = w.type.coerceIn(0, 13).toByte()
            p[off + 1] = w.x.coerceIn(0, 127).toByte()
            p[off + 2] = w.y.coerceIn(0, 31).toByte()
            p[off + 3] = w.flags.toByte()
        }
        return sendAndAck(p)
    }
}
