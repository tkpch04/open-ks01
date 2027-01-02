// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026-2027 Timothy Kenneth (tkpch04)
package org.openks01.companion

import android.app.AlertDialog
import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.hardware.usb.UsbConstants
import android.hardware.usb.UsbDevice
import android.hardware.usb.UsbDeviceConnection
import android.hardware.usb.UsbEndpoint
import android.hardware.usb.UsbInterface
import android.hardware.usb.UsbManager
import android.net.Uri
import android.os.Build
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.widget.LinearLayout
import android.widget.ProgressBar
import android.widget.ScrollView
import android.widget.TextView
import java.nio.ByteBuffer
import java.nio.ByteOrder
import java.util.concurrent.CountDownLatch
import java.util.concurrent.Executors
import java.util.concurrent.TimeUnit
import java.util.zip.Inflater

internal data class EkfInfo(
    val totalSize: Int,
    val storedCrc: Long,
    val label: String,
    val core: ByteArray,
    val initialSp: Long
)

internal object EkfFlasher {
    private const val EKF_MAGIC = 0x19761024L
    private const val EKF_HEADER_SIZE = 0x13C
    private const val EKF_DATA_OFFSET = EKF_HEADER_SIZE + 32 + 16
    private const val NXP_VID = 0x1FC9
    private val NXP_PIDS = setOf(0x0130, 0x0135)
    private const val STOCK_VID = 0x20B1
    private const val STOCK_PID = 0x0008

    private const val CMD_SKIP_DCD_HDR = 0x0C0C
    private const val CMD_NOR_INIT_ID = 0x15A0
    private const val CMD_NOR_ERASE_4K = 0x15A3
    private const val CMD_NOR_WRITE_4K = 0x15A5
    private const val CMD_NOR_READ = 0x15A6
    private const val CMD_NOR_REBOOT = 0x15A8
    private const val SDP_SKIP_DCD_OK = 0x900DD009L

    private const val SECTOR_SIZE = 4096
    private const val IVT_ADDR = 0x1000
    private const val CORE_BASE_ADDR = 0x2000
    private const val MAX_SAFE_CORE = 0x3D000
    private const val ACTION_USB_PERM = "org.openks01.companion.USB_FLASH_PERM"

    private val flashExec = Executors.newSingleThreadExecutor()

    private fun readU32Le(b: ByteArray, off: Int): Long {
        if (off < 0 || off + 4 > b.size) error("Unexpected EOF at 0x${off.toString(16)}")
        return (b[off].toLong() and 0xFF) or
            ((b[off + 1].toLong() and 0xFF) shl 8) or
            ((b[off + 2].toLong() and 0xFF) shl 16) or
            ((b[off + 3].toLong() and 0xFF) shl 24)
    }

    private fun ks01Crc32(data: ByteArray): Long {
        var crc = 0xFFFFFFFFL
        for (byte in data) {
            crc = crc xor (byte.toLong() and 0xFF)
            repeat(8) {
                crc = if ((crc and 1L) != 0L) (crc ushr 1) xor 0xEDB88320L else crc ushr 1
            }
        }
        return crc and 0xFFFFFFFFL
    }

    private fun decompressCzip(blob: ByteArray): ByteArray {
        if (blob.size < 16) error("CZip1.00 blob too small")
        val magic = String(blob, 0, 8, Charsets.US_ASCII)
        if (magic != "CZip1.00") error("Missing CZip1.00 magic")
        val expectedLen = readU32Le(blob, 8).toInt()
        val storedTailCrc = readU32Le(blob, blob.size - 4)
        val inflater = Inflater(true)
        inflater.setInput(blob, 12, blob.size - 16)
        val out = ByteArray(expectedLen)
        var total = 0
        try {
            while (!inflater.finished() && total < expectedLen) {
                val n = inflater.inflate(out, total, expectedLen - total)
                if (n == 0) break
                total += n
            }
        } finally {
            inflater.end()
        }
        if (total != expectedLen) error("Decompress size mismatch: got $total, expected $expectedLen")
        val calcCrc = ks01Crc32(out)
        if (calcCrc != storedTailCrc) {
            error("CZip CRC mismatch: stored=0x${storedTailCrc.toString(16)}, calc=0x${calcCrc.toString(16)}")
        }
        return out
    }

    fun unpackEkf(bytes: ByteArray): EkfInfo {
        if (bytes.size < EKF_DATA_OFFSET + 12) error("File too small: ${bytes.size} bytes")
        val magic = readU32Le(bytes, 0x00)
        if (magic != EKF_MAGIC) error("Invalid EKF magic: 0x${magic.toString(16)}")
        val hdrSize = readU32Le(bytes, 0x04).toInt()
        if (hdrSize != EKF_HEADER_SIZE) error("Unexpected header size: 0x${hdrSize.toString(16)}")
        val totalSize = readU32Le(bytes, 0x08).toInt()
        if (totalSize != bytes.size) error("Size mismatch: header=$totalSize, actual=${bytes.size}")
        val storedCrc = readU32Le(bytes, 0x0C)
        val copy = bytes.copyOf()
        for (i in 0x0C until 0x10) copy[i] = 0
        val computedCrc = ks01Crc32(copy)
        if (storedCrc != computedCrc) {
            error("EKF CRC mismatch: stored=0x${storedCrc.toString(16)}, calc=0x${computedCrc.toString(16)}")
        }
        val labelBytes = bytes.copyOfRange(0x20, EKF_HEADER_SIZE)
        val labelSb = StringBuilder()
        var i = 0
        while (i + 1 < labelBytes.size) {
            val ch = (labelBytes[i].toInt() and 0xFF) or ((labelBytes[i + 1].toInt() and 0xFF) shl 8)
            if (ch == 0) break
            labelSb.append(ch.toChar())
            i += 2
        }
        val dataOff = readU32Le(bytes, EKF_HEADER_SIZE + 0x18).toInt()
        val dataLen = readU32Le(bytes, EKF_HEADER_SIZE + 0x1C).toInt()
        if (dataOff < 0 || dataLen <= 0 || dataOff + dataLen > bytes.size) error("Invalid payload range")
        val core = decompressCzip(bytes.copyOfRange(dataOff, dataOff + dataLen))
        if (core.size > MAX_SAFE_CORE) error("CORE.BIN too large (${core.size} B > max $MAX_SAFE_CORE B)")
        return EkfInfo(totalSize, storedCrc, labelSb.toString(), core, readU32Le(core, 0))
    }

    private fun awaitPermission(ctx: Context, mgr: UsbManager, dev: UsbDevice): Boolean {
        if (mgr.hasPermission(dev)) return true
        val latch = CountDownLatch(1)
        var granted = false
        val rx = object : BroadcastReceiver() {
            override fun onReceive(c: Context?, intent: Intent?) {
                if (intent?.action == ACTION_USB_PERM) {
                    granted = intent.getBooleanExtra(UsbManager.EXTRA_PERMISSION_GRANTED, false) || mgr.hasPermission(dev)
                    latch.countDown()
                }
            }
        }
        val filter = IntentFilter(ACTION_USB_PERM)
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            ctx.registerReceiver(rx, filter, Context.RECEIVER_NOT_EXPORTED)
        } else {
            ctx.registerReceiver(rx, filter)
        }
        val flags = PendingIntent.FLAG_UPDATE_CURRENT or if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) PendingIntent.FLAG_MUTABLE else 0
        val permIntent = Intent(ACTION_USB_PERM).setPackage(ctx.packageName)
        val pi = PendingIntent.getBroadcast(ctx, 0, permIntent, flags)
        mgr.requestPermission(dev, pi)
        latch.await(20, TimeUnit.SECONDS)
        try { ctx.unregisterReceiver(rx) } catch (_: Exception) {}
        return granted || mgr.hasPermission(dev)
    }

    private fun triggerStockBootloader(ctx: Context, mgr: UsbManager): Boolean {
        val dev = mgr.deviceList.values.firstOrNull { it.vendorId == STOCK_VID && it.productId == STOCK_PID } ?: return false
        if (!awaitPermission(ctx, mgr, dev)) return false
        val conn = mgr.openDevice(dev) ?: return false
        return try {
            val buf = ByteArray(0x234)
            conn.controlTransfer(0x80, 0x06, 0x03D9, 0x0409, buf, buf.size, 1000)
            true
        } catch (_: Exception) {
            false
        } finally {
            conn.close()
        }
    }

    private class SdpSession(
        private val conn: UsbDeviceConnection,
        private val intf: UsbInterface,
        private val epIn: UsbEndpoint,
        private val epOut: UsbEndpoint?
    ) : AutoCloseable {
        fun sendReport(data: ByteArray) {
            val rc = if (epOut != null) {
                conn.bulkTransfer(epOut, data, data.size, 2000)
            } else {
                // HID SET_REPORT (Output) fallback
                val reportId = data[0].toInt() and 0xFF
                conn.controlTransfer(0x21, 0x09, 0x0200 or reportId, intf.id, data, data.size, 2000)
            }
            if (rc < 0) error("SDP USB write failed (rc=$rc)")
        }

        fun sendCmd(opcode: Int, addr: Int, count: Int) {
            val pkt = ByteArray(17)
            pkt[0] = 0x01
            pkt[1] = (opcode and 0xFF).toByte()
            pkt[2] = ((opcode shr 8) and 0xFF).toByte()
            pkt[3] = ((addr shr 24) and 0xFF).toByte()
            pkt[4] = ((addr shr 16) and 0xFF).toByte()
            pkt[5] = ((addr shr 8) and 0xFF).toByte()
            pkt[6] = (addr and 0xFF).toByte()
            pkt[7] = 0x00
            pkt[8] = ((count shr 24) and 0xFF).toByte()
            pkt[9] = ((count shr 16) and 0xFF).toByte()
            pkt[10] = ((count shr 8) and 0xFF).toByte()
            pkt[11] = (count and 0xFF).toByte()
            sendReport(pkt)
        }

        fun readReport(expectedId: Int, timeoutMs: Int): ByteArray {
            val deadline = System.currentTimeMillis() + timeoutMs.coerceAtLeast(300)
            // HID Report ID 4 on NXP SDP is 1 + 64 = 65 bytes (exceeds epIn.maxPacketSize = 64).
            val buf = ByteArray(maxOf(65, epIn.maxPacketSize))
            var lastN = -999
            var lastId = -1
            while (true) {
                val n = conn.bulkTransfer(epIn, buf, buf.size, 350)
                lastN = n
                if (n > 0) {
                    val id = buf[0].toInt() and 0xFF
                    lastId = id
                    if (id == expectedId) {
                        return buf.copyOfRange(1, n)
                    }
                }
                if (System.currentTimeMillis() >= deadline) {
                    error("Timeout waiting for SDP Report ID $expectedId (lastN=$lastN, lastId=$lastId, maxPkt=${epIn.maxPacketSize})")
                }
            }
        }

        fun norInitId(): Int {
            sendCmd(CMD_NOR_INIT_ID, 0, 0)
            readReport(3, 2500)
            val r4 = readReport(4, 2500)
            if (r4.size < 6) error("Short NOR_INIT_ID response")
            val status = ByteBuffer.wrap(r4, 0, 4).order(ByteOrder.LITTLE_ENDIAN).int
            if (status != 0) error("NOR_INIT_ID error 0x${status.toUInt().toString(16)}")
            return (r4[4].toInt() and 0xFF) or ((r4[5].toInt() and 0xFF) shl 8)
        }

        fun norRead(addr: Int, len: Int): ByteArray {
            val out = ByteArray(len)
            var off = 0
            while (off < len) {
                val chunk = (len - off).coerceAtMost(SECTOR_SIZE)
                sendCmd(CMD_NOR_READ, addr + off, chunk)
                readReport(3, 2500)
                var got = 0
                while (got < chunk) {
                    val r4 = readReport(4, 2500)
                    val take = r4.size.coerceAtMost(chunk - got)
                    System.arraycopy(r4, 0, out, off + got, take)
                    got += take
                }
                off += chunk
            }
            return out
        }

        fun norErase4k(addr: Int) {
            sendCmd(CMD_NOR_ERASE_4K, addr, 0)
            readReport(3, 4500)
            val r4 = readReport(4, 4500)
            val status = if (r4.size >= 4) ByteBuffer.wrap(r4, 0, 4).order(ByteOrder.LITTLE_ENDIAN).int else 1
            if (status != 0) error("Erase 0x${addr.toString(16)} failed (0x${status.toUInt().toString(16)})")
        }

        fun norWrite4k(addr: Int, data: ByteArray) {
            sendCmd(CMD_NOR_WRITE_4K, addr, data.size)
            var off = 0
            while (off < data.size) {
                val take = (data.size - off).coerceAtMost(1024)
                val pkt = ByteArray(1025)
                pkt[0] = 0x02
                System.arraycopy(data, off, pkt, 1, take)
                sendReport(pkt)
                off += take
            }
            readReport(3, 4500)
            val r4 = readReport(4, 4500)
            val status = if (r4.size >= 4) ByteBuffer.wrap(r4, 0, 4).order(ByteOrder.LITTLE_ENDIAN).int else 1
            if (status != 0) error("Write 0x${addr.toString(16)} failed (0x${status.toUInt().toString(16)})")
        }

        fun safeReboot(): Boolean {
            return try {
                sendCmd(CMD_SKIP_DCD_HDR, 0, 0)
                readReport(3, 1500)
                val r4 = readReport(4, 1500)
                val skipStatus = if (r4.size >= 4) ByteBuffer.wrap(r4, 0, 4).order(ByteOrder.LITTLE_ENDIAN).int.toLong() and 0xFFFFFFFFL else -1L
                when (skipStatus) {
                    0L -> true
                    SDP_SKIP_DCD_OK -> {
                        sendCmd(CMD_NOR_REBOOT, 0, 0)
                        readReport(3, 1000)
                        val rr = readReport(4, 1000)
                        rr.size >= 4 && ByteBuffer.wrap(rr, 0, 4).order(ByteOrder.LITTLE_ENDIAN).int == 0
                    }
                    else -> false
                }
            } catch (_: Exception) {
                false
            }
        }

        override fun close() {
            try { conn.releaseInterface(intf) } catch (_: Exception) {}
            try { conn.close() } catch (_: Exception) {}
        }
    }

    private fun openSdp(ctx: Context, mgr: UsbManager, waitMs: Long): SdpSession? {
        val deadline = System.currentTimeMillis() + waitMs
        while (System.currentTimeMillis() < deadline) {
            val dev = mgr.deviceList.values.firstOrNull { it.vendorId == NXP_VID && it.productId in NXP_PIDS }
            if (dev != null) {
                if (!awaitPermission(ctx, mgr, dev)) error("USB permission denied for KS01 Bootloader")
                val conn = mgr.openDevice(dev)
                if (conn != null) {
                    for (i in 0 until dev.interfaceCount) {
                        val intf = dev.getInterface(i)
                        if (intf.interfaceClass != UsbConstants.USB_CLASS_HID) continue
                        var epIn: UsbEndpoint? = null
                        var epOut: UsbEndpoint? = null
                        for (e in 0 until intf.endpointCount) {
                            val ep = intf.getEndpoint(e)
                            if (ep.direction == UsbConstants.USB_DIR_IN) epIn = ep
                            else if (ep.direction == UsbConstants.USB_DIR_OUT) epOut = ep
                        }
                        if (epIn != null && conn.claimInterface(intf, true)) {
                            return SdpSession(conn, intf, epIn, epOut)
                        }
                    }
                    conn.close()
                }
            }
            Thread.sleep(250)
        }
        return null
    }

    fun startFlashDialog(activity: MainActivity, uri: Uri) {
        val wrap = LinearLayout(activity).apply {
            orientation = LinearLayout.VERTICAL
            setBackgroundColor(Palette.SURFACE)
            setPadding(activity.dp(16), activity.dp(12), activity.dp(16), activity.dp(12))
        }
        val stageTv = TextView(activity).apply {
            text = "Reading EKF file..."
            textSize = 13f
            setTextColor(Palette.TEXT)
        }
        val progBar = ProgressBar(activity, null, android.R.attr.progressBarStyleHorizontal).apply {
            max = 100
            progress = 2
        }
        val logTv = TextView(activity).apply {
            text = ""
            textSize = 11f
            setTextColor(Palette.SECONDARY)
        }
        val logScroll = ScrollView(activity).apply { addView(logTv) }
        wrap.addView(stageTv, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { bottomMargin = activity.dp(8) })
        wrap.addView(progBar, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { bottomMargin = activity.dp(8) })
        wrap.addView(logScroll, LinearLayout.LayoutParams(MATCH_PARENT, activity.dp(160)))

        val dlg = AlertDialog.Builder(activity)
            .setTitle("Firmware Flasher (USB OTG)")
            .setView(wrap)
            .setCancelable(false)
            .setNegativeButton("Close", null)
            .show()
        dlg.window?.addFlags(android.view.WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
        val closeBtn = dlg.getButton(AlertDialog.BUTTON_NEGATIVE)
        closeBtn.isEnabled = false

        val logs = StringBuilder()
        fun log(msg: String, pct: Int? = null) {
            activity.runOnUiThread {
                stageTv.text = msg
                if (pct != null) progBar.progress = pct.coerceIn(0, 100)
                logs.append(msg).append('\n')
                logTv.text = logs.toString()
                logScroll.post { logScroll.fullScroll(ScrollView.FOCUS_DOWN) }
            }
        }

        flashExec.execute {
            try {
                val maxFileBytes = 2 * 1024 * 1024
                val bytes = activity.contentResolver.openInputStream(uri)?.use { ins ->
                    val out = java.io.ByteArrayOutputStream()
                    val buf = ByteArray(8192)
                    var total = 0
                    while (true) {
                        val n = ins.read(buf)
                        if (n <= 0) break
                        total += n
                        if (total > maxFileBytes) error("File too large (> 2 MB); please pick a valid .ekf firmware")
                        out.write(buf, 0, n)
                    }
                    out.toByteArray()
                } ?: error("Cannot read selected file")
                val info = unpackEkf(bytes)
                log("Verified EKF: ${info.label} (${info.core.size} B, CRC 0x${info.storedCrc.toString(16)})", 8)

                val mgr = activity.getSystemService(Context.USB_SERVICE) as UsbManager
                var sdp = openSdp(activity, mgr, 600L)
                if (sdp == null) {
                    if (activity.hid.isConnected) {
                        log("Switching OpenKS01 to bootloader...", 12)
                        activity.hid.rebootToBootloader()
                        activity.hid.disconnect()
                        sdp = openSdp(activity, mgr, 8000L)
                    }
                }
                if (sdp == null) {
                    if (triggerStockBootloader(activity, mgr)) {
                        log("Found stock KS01 (20B1:0008), switching to bootloader...", 12)
                        sdp = openSdp(activity, mgr, 9000L)
                    }
                }
                if (sdp == null) {
                    error("Bootloader (1FC9:0130) not found. Connect KS01 or hold the button near USB-C while plugging in.")
                }

                sdp.use { dev ->
                    val fid = dev.norInitId()
                    log("Connected! SPI NOR Flash ID: 0x${fid.toString(16).uppercase()}", 16)

                    val ivt = dev.norRead(IVT_ADDR, SECTOR_SIZE)
                    val ivtHdr = readU32Le(ivt, 0)
                    if ((ivtHdr and 0xFEFF00FFL) != 0x402000D1L) {
                        error("Unexpected IVT header 0x${ivtHdr.toString(16)} (aborted safely)")
                    }
                    val aligned = (info.core.size + SECTOR_SIZE - 1) and (SECTOR_SIZE - 1).inv()
                    val bootLen = 0x2000 + aligned
                    val oldBootLen = readU32Le(ivt, 0x24).toInt()
                    log("IVT OK (boot_len=0x${oldBootLen.toString(16)})", 20)

                    val total = aligned / SECTOR_SIZE
                    for (s in 0 until total) {
                        val addr = CORE_BASE_ADDR + s * SECTOR_SIZE
                        val page = ByteArray(SECTOR_SIZE) { 0xFF.toByte() }
                        val start = s * SECTOR_SIZE
                        val copyLen = (info.core.size - start).coerceAtMost(SECTOR_SIZE)
                        System.arraycopy(info.core, start, page, 0, copyLen)
                        log("Flashing sector ${s + 1}/$total (0x${addr.toString(16)})...", 20 + ((s + 1) * 74) / total)
                        dev.norErase4k(addr)
                        dev.norWrite4k(addr, page)
                        val rb = dev.norRead(addr, SECTOR_SIZE)
                        if (!rb.contentEquals(page)) error("Verify mismatch at 0x${addr.toString(16)}!")
                    }

                    if (oldBootLen != -1 && bootLen > oldBootLen) {
                        log("Updating IVT boot_len -> 0x${bootLen.toString(16)}", 96)
                        ByteBuffer.wrap(ivt, 0x24, 4).order(ByteOrder.LITTLE_ENDIAN).putInt(bootLen)
                        dev.norErase4k(IVT_ADDR)
                        dev.norWrite4k(IVT_ADDR, ivt)
                        val rbIvt = dev.norRead(IVT_ADDR, 64)
                        if (!rbIvt.contentEquals(ivt.copyOfRange(0, 64))) error("IVT verify mismatch!")
                    }

                    val rebooted = dev.safeReboot()
                    val doneMsg = if (rebooted) {
                        "SUCCESS! Flashed & verified $total sectors (${aligned / 1024} KB). Rebooting KS01..."
                    } else {
                        "SUCCESS! Flashed & verified $total sectors (${aligned / 1024} KB). Unplug & replug USB-C."
                    }
                    log(doneMsg, 100)
                }
            } catch (e: Exception) {
                log("ERROR: ${e.message ?: e.javaClass.simpleName}", null)
            } finally {
                activity.runOnUiThread { closeBtn.isEnabled = true }
            }
        }
    }
}
