// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026-2027 Timothy Kenneth (tkpch04)
package org.openks01.companion

import android.app.Activity
import android.content.Context
import android.content.Intent
import android.content.res.ColorStateList
import android.graphics.drawable.GradientDrawable
import android.net.Uri
import android.os.Build
import android.os.Handler
import android.os.Looper
import android.provider.Settings
import android.view.Gravity
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.widget.CheckBox
import android.widget.LinearLayout
import android.widget.ProgressBar
import android.widget.ScrollView
import android.widget.TextView
import android.widget.Toast
import androidx.appcompat.app.AlertDialog
import androidx.core.content.FileProvider
import java.io.File
import java.io.FileOutputStream
import java.net.HttpURLConnection
import java.net.URL
import java.util.concurrent.Executors

data class ReleaseInfo(
    val tag: String,
    val htmlUrl: String,
    val apkUrl: String?,
    val ekfUrl: String?
)

object Updater {
    const val APP_VERSION = "2.3.1"
    private const val GITHUB_REPO = "tkpch04/open-ks01"

    fun currentVersion(context: Context): String = try {
        @Suppress("DEPRECATION")
        context.packageManager.getPackageInfo(context.packageName, 0).versionName ?: APP_VERSION
    } catch (_: Exception) {
        APP_VERSION
    }
    private const val PREFS_NAME = "openks01_prefs"
    private const val KEY_HIDE_WELCOME = "hide_welcome_guide"

    private val netExec = Executors.newSingleThreadExecutor()
    private val mainHandler = Handler(Looper.getMainLooper())

    fun shouldShowWelcome(context: Context): Boolean =
        !context.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)
            .getBoolean(KEY_HIDE_WELCOME, false)

    fun setHideWelcome(context: Context, hide: Boolean) {
        context.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)
            .edit().putBoolean(KEY_HIDE_WELCOME, hide).apply()
    }

    fun parseSemver(s: String): Triple<Int, Int, Int> {
        val parts = s.trim().trimStart('v', 'V')
            .split('.', '-', '+')
            .mapNotNull { it.toIntOrNull() }
        return Triple(
            parts.getOrElse(0) { 0 },
            parts.getOrElse(1) { 0 },
            parts.getOrElse(2) { 0 }
        )
    }

    fun parseFwVerFromEkfUrl(url: String): Int? {
        val fname = url.substringAfterLast('/')
        val stem = fname.removeSuffix(".ekf")
        val idx = stem.lastIndexOf("_v")
        if (idx < 0) return null
        val digits = stem.substring(idx + 2).takeWhile { it in '0'..'9' }
        return digits.toIntOrNull()?.takeIf { it > 0 }
    }

    fun isNewerVersion(remoteTag: String, current: String = APP_VERSION): Boolean {
        val (r1, r2, r3) = parseSemver(remoteTag)
        val (c1, c2, c3) = parseSemver(current)
        if (r1 != c1) return r1 > c1
        if (r2 != c2) return r2 > c2
        return r3 > c3
    }

    private fun parseTagFromLocation(location: String): String? {
        val marker = "/$GITHUB_REPO/releases/tag/"
        val idx = location.indexOf(marker)
        if (idx < 0) return null
        val rest = location.substring(idx + marker.length)
        val tag = rest.substringBefore('?').substringBefore('#').substringBefore('/').trim()
        return tag.ifEmpty { null }
    }

    private fun parseAssetFromExpandedHtml(html: String, filename: String): String? {
        val needle = "/$GITHUB_REPO/releases/download/"
        val target = "/${filename.lowercase()}"
        var start = 0
        while (true) {
            val idx = html.indexOf(needle, start)
            if (idx < 0) return null
            val pathStart = idx + needle.length
            var end = pathStart
            while (end < html.length && html[end] !in charArrayOf('"', '\'', '<', '>', ' ')) end++
            val path = html.substring(pathStart, end)
            if (path.lowercase().endsWith(target)) {
                return "https://github.com$needle$path"
            }
            start = end
        }
    }

    private fun parseEkfAssetFromExpandedHtml(html: String): String? {
        val needle = "/$GITHUB_REPO/releases/download/"
        var fallback: String? = null
        var start = 0
        while (true) {
            val idx = html.indexOf(needle, start)
            if (idx < 0) return fallback
            val pathStart = idx + needle.length
            var end = pathStart
            while (end < html.length && html[end] !in charArrayOf('"', '\'', '<', '>', ' ')) end++
            val path = html.substring(pathStart, end)
            val fname = path.substringAfterLast('/').lowercase()
            if (fname.endsWith(".ekf") && !fname.contains("fault_test")) {
                val url = "https://github.com$needle$path"
                if (fname.startsWith("open_ks01_v")) return url
                if (fname == "open_ks01.ekf" && fallback == null) fallback = url
            }
            start = end
        }
    }

    // Uses github.com redirect + expanded_assets HTML instead of api.github.com
    // to avoid the 60 req/hr unauthenticated GitHub API rate limit on mobile CGNAT IPs.
    fun checkLatestRelease(): ReleaseInfo? {
        val latestUrl = "https://github.com/$GITHUB_REPO/releases/latest"
        val conn = (URL(latestUrl).openConnection() as HttpURLConnection).apply {
            requestMethod = "HEAD"
            instanceFollowRedirects = false
            connectTimeout = 8000
            readTimeout = 8000
            setRequestProperty("User-Agent", "OpenKS01-Android/$APP_VERSION")
        }
        val tag = try {
            val code = conn.responseCode
            val loc = conn.getHeaderField("Location").orEmpty()
            if (code in 300..399) parseTagFromLocation(loc) else null
        } finally {
            conn.disconnect()
        } ?: return null

        val htmlUrl = "https://github.com/$GITHUB_REPO/releases/tag/$tag"
        val assetsUrl = "https://github.com/$GITHUB_REPO/releases/expanded_assets/$tag"
        val assetsHtml = try {
            val ac = (URL(assetsUrl).openConnection() as HttpURLConnection).apply {
                requestMethod = "GET"
                instanceFollowRedirects = true
                connectTimeout = 8000
                readTimeout = 8000
                setRequestProperty("User-Agent", "OpenKS01-Android/$APP_VERSION")
            }
            try {
                if (ac.responseCode == 200) ac.inputStream.bufferedReader().use { it.readText() } else ""
            } finally {
                ac.disconnect()
            }
        } catch (_: Exception) {
            ""
        }

        val apkUrl = parseAssetFromExpandedHtml(assetsHtml, "open-ks01-companion.apk")
        val ekfUrl = parseEkfAssetFromExpandedHtml(assetsHtml)
        return ReleaseInfo(tag, htmlUrl, apkUrl, ekfUrl)
    }

    fun checkInBackground(activity: MainActivity, manual: Boolean = false) {
        if (manual) {
            Toast.makeText(activity, "Checking GitHub releases...", Toast.LENGTH_SHORT).show()
        }
        netExec.execute {
            val rel = try {
                checkLatestRelease()
            } catch (_: Exception) {
                null
            }
            mainHandler.post {
                if (activity.isFinishing || activity.isDestroyed) return@post
                val curVer = currentVersion(activity)
                val appNewer = rel != null && isNewerVersion(rel.tag, curVer)
                val remoteFw = rel?.ekfUrl?.let { parseFwVerFromEkfUrl(it) }
                val fwNewer = activity.fwVersion > 0 && remoteFw != null && remoteFw > activity.fwVersion
                if (rel != null && appNewer) {
                    showUpdateDialog(activity, rel)
                } else if (rel != null && fwNewer && manual) {
                    Toast.makeText(
                        activity,
                        "App up to date (v$curVer). Firmware v$remoteFw available (flash via Windows app).",
                        Toast.LENGTH_LONG
                    ).show()
                } else if (manual) {
                    val msg = if (rel != null) "Up to date (v$curVer)" else "Update check failed (offline)"
                    Toast.makeText(activity, msg, Toast.LENGTH_SHORT).show()
                }
            }
        }
    }

    fun showWelcomeDialog(activity: MainActivity) {
        val dp = { v: Int -> (v * activity.resources.displayMetrics.density).toInt() }
        val scroll = ScrollView(activity).apply { isVerticalScrollBarEnabled = false }
        val wrap = LinearLayout(activity).apply {
            orientation = LinearLayout.VERTICAL
            setBackgroundColor(Palette.SURFACE)
            setPadding(dp(18), dp(14), dp(18), dp(8))
        }
        wrap.addView(TextView(activity).apply {
            text = "Hardware DSP, ES9038Q2M DAC & OLED companion for F.Audio KS01."
            textSize = 13f
            setTextColor(Palette.TEXT)
            setPadding(0, 0, 0, dp(10))
        })

        val bullets = listOf(
            "Parametric EQ" to "Drag nodes for Freq/Gain, pinch to adjust Q, double-tap to zero. Switch 3/5/7/10 active bands or paste Squiglink / AutoEQ filters.",
            "Exclusive USB Audio" to "OpenKS01 only claims Control HID #2 so Poweramp, Apple Music, HiBy, and Spotify keep bit-perfect USB Audio.",
            "DAC & Live OLED" to "Tune ES9038Q2M filters, Independent HW volume, live OLED modes, and Show Title (Now Playing) with 1-tap Sync.",
            "8-Gesture Buttons" to "Remap Right, Left, and Both physical buttons. Tap SAVE in the header to persist changes to Flash."
        )
        for ((head, body) in bullets) {
            wrap.addView(TextView(activity).apply {
                text = head
                textSize = 12.5f
                applyTabular(bold = true)
                setTextColor(Palette.ACCENT)
                setPadding(0, dp(4), 0, dp(1))
            })
            wrap.addView(TextView(activity).apply {
                text = body
                textSize = 12.5f
                setTextColor(Palette.SECONDARY)
                setPadding(0, 0, 0, dp(6))
            })
        }

        val dontShow = CheckBox(activity).apply {
            text = "Don't show again"
            textSize = 13f
            setTextColor(Palette.TEXT)
            buttonTintList = ColorStateList.valueOf(Palette.ACCENT)
            isChecked = !shouldShowWelcome(activity)
            setPadding(dp(4), dp(8), 0, dp(4))
        }
        wrap.addView(dontShow)
        scroll.addView(wrap, MATCH_PARENT, WRAP_CONTENT)

        val dlg = AlertDialog.Builder(activity, android.R.style.Theme_DeviceDefault_Dialog_Alert)
            .setTitle("OpenKS01 v${currentVersion(activity)} - Quick Guide")
            .setView(scroll)
            .setPositiveButton("Got It") { _, _ ->
                setHideWelcome(activity, dontShow.isChecked)
            }
            .create()
        dlg.window?.setBackgroundDrawable(GradientDrawable().apply {
            setColor(Palette.SURFACE)
            setStroke(dp(1), Palette.HAIRLINE)
            cornerRadius = dp(4).toFloat()
        })
        dlg.show()
        dlg.getButton(AlertDialog.BUTTON_POSITIVE)?.setTextColor(Palette.ACCENT)
    }

    private fun showUpdateDialog(activity: MainActivity, rel: ReleaseInfo) {
        val dp = { v: Int -> (v * activity.resources.displayMetrics.density).toInt() }
        val curVer = currentVersion(activity)
        val appNewer = isNewerVersion(rel.tag, curVer)
        val remoteFw = rel.ekfUrl?.let { parseFwVerFromEkfUrl(it) }
        val fwConnected = activity.fwVersion > 0
        val fwNewer = fwConnected && remoteFw != null && remoteFw > activity.fwVersion
        val wrap = LinearLayout(activity).apply {
            orientation = LinearLayout.VERTICAL
            setBackgroundColor(Palette.SURFACE)
            setPadding(dp(18), dp(14), dp(18), dp(10))
        }
        val subtitle = buildString {
            append(
                if (appNewer) "Android App: v$curVer -> ${rel.tag}  (UPDATE NEEDED)\n"
                else "Android App: v$curVer  (up to date)\n"
            )
            when {
                fwConnected && remoteFw != null && fwNewer ->
                    append("KS01 Firmware: v${activity.fwVersion} -> v$remoteFw  (UPDATE NEEDED - flash on Windows)\n\n")
                fwConnected && remoteFw != null ->
                    append("KS01 Firmware: v${activity.fwVersion}  (up to date)\n\n")
                remoteFw != null ->
                    append("KS01 Firmware: not connected  (release has v$remoteFw)\n\n")
                else -> append("\n")
            }
            when {
                appNewer && fwNewer ->
                    append("Both the Android app and KS01 firmware have updates. Install the APK here, and flash firmware via Windows.")
                appNewer ->
                    append("Only the Android app needs updating. No firmware flash required.")
                else ->
                    append("Only the KS01 firmware needs updating (flash via the Windows desktop app).")
            }
        }
        val infoTv = TextView(activity).apply {
            text = subtitle
            textSize = 13f
            setTextColor(Palette.TEXT)
        }
        val progressTv = TextView(activity).apply {
            text = ""
            textSize = 12f
            applyTabular()
            setTextColor(Palette.ACCENT)
            setPadding(0, dp(8), 0, dp(4))
            visibility = android.view.View.GONE
        }
        val progressBar = ProgressBar(activity, null, android.R.attr.progressBarStyleHorizontal).apply {
            max = 100
            progress = 0
            progressTintList = ColorStateList.valueOf(Palette.ACCENT)
            visibility = android.view.View.GONE
        }
        wrap.addView(infoTv)
        wrap.addView(progressTv)
        wrap.addView(progressBar, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT))

        val dlg = AlertDialog.Builder(activity, android.R.style.Theme_DeviceDefault_Dialog_Alert)
            .setTitle("Update Available: ${rel.tag}")
            .setView(wrap)
            .setPositiveButton("Download & Install", null)
            .setNeutralButton("Release Page") { _, _ ->
                activity.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(rel.htmlUrl)))
            }
            .setNegativeButton("Later", null)
            .create()

        dlg.window?.setBackgroundDrawable(GradientDrawable().apply {
            setColor(Palette.SURFACE)
            setStroke(dp(1), Palette.ACCENT)
            cornerRadius = dp(4).toFloat()
        })
        dlg.show()

        val installBtn = dlg.getButton(AlertDialog.BUTTON_POSITIVE)
        installBtn?.setTextColor(Palette.ACCENT)
        dlg.getButton(AlertDialog.BUTTON_NEUTRAL)?.setTextColor(Palette.TEXT)
        dlg.getButton(AlertDialog.BUTTON_NEGATIVE)?.setTextColor(Palette.SECONDARY)

        installBtn?.setOnClickListener {
            val apkUrl = rel.apkUrl
            if (apkUrl == null) {
                activity.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(rel.htmlUrl)))
                dlg.dismiss()
                return@setOnClickListener
            }
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O && !activity.packageManager.canRequestPackageInstalls()) {
                Toast.makeText(activity, "Allow 'Install unknown apps' for OpenKS01, then tap Download & Install again", Toast.LENGTH_LONG).show()
                val permIntent = Intent(Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES, Uri.parse("package:${activity.packageName}"))
                activity.startActivity(permIntent)
                return@setOnClickListener
            }

            installBtn.isEnabled = false
            progressTv.visibility = android.view.View.VISIBLE
            progressBar.visibility = android.view.View.VISIBLE
            progressTv.text = "Downloading open-ks01-companion.apk..."

            downloadAndInstallApk(
                activity = activity,
                apkUrl = apkUrl,
                onProgress = { pct ->
                    mainHandler.post {
                        progressBar.progress = pct
                        progressTv.text = "Downloading... $pct%"
                    }
                },
                onResult = { ok, err ->
                    mainHandler.post {
                        if (ok) {
                            dlg.dismiss()
                        } else {
                            installBtn.isEnabled = true
                            progressTv.setTextColor(Palette.SECONDARY)
                            progressTv.text = err ?: "Download failed"
                        }
                    }
                }
            )
        }
    }

    private fun downloadAndInstallApk(
        activity: Activity,
        apkUrl: String,
        onProgress: (Int) -> Unit,
        onResult: (Boolean, String?) -> Unit
    ) {
        val expectedPrefix = "https://github.com/$GITHUB_REPO/releases/download/"
        if (!apkUrl.startsWith(expectedPrefix)) {
            onResult(false, "Refused untrusted APK URL")
            return
        }
        netExec.execute {
            try {
                val outDir = File(activity.cacheDir, "updates").apply { mkdirs() }
                val outFile = File(outDir, "open-ks01-companion.apk")
                val conn = (URL(apkUrl).openConnection() as HttpURLConnection).apply {
                    instanceFollowRedirects = true
                    connectTimeout = 15000
                    readTimeout = 30000
                    setRequestProperty("User-Agent", "OpenKS01-Android/$APP_VERSION")
                }
                try {
                    if (conn.responseCode != 200) {
                        onResult(false, "HTTP ${conn.responseCode}")
                        return@execute
                    }
                    val total = conn.contentLengthLong
                    var downloaded = 0L
                    val buf = ByteArray(16 * 1024)
                    conn.inputStream.use { input ->
                        FileOutputStream(outFile).use { output ->
                            while (true) {
                                val n = input.read(buf)
                                if (n <= 0) break
                                output.write(buf, 0, n)
                                downloaded += n
                                if (total > 0) {
                                    onProgress(((downloaded * 100L) / total).toInt().coerceIn(0, 100))
                                }
                            }
                        }
                    }
                } finally {
                    conn.disconnect()
                }

                if (outFile.length() < 300_000) {
                    outFile.delete()
                    onResult(false, "Downloaded APK looks truncated")
                    return@execute
                }
                val hdr = ByteArray(2)
                outFile.inputStream().use { it.read(hdr) }
                if (hdr[0] != 'P'.code.toByte() || hdr[1] != 'K'.code.toByte()) {
                    outFile.delete()
                    onResult(false, "Invalid APK archive header")
                    return@execute
                }

                val uri = FileProvider.getUriForFile(activity, "${activity.packageName}.fileprovider", outFile)
                val installIntent = Intent(Intent.ACTION_VIEW).apply {
                    setDataAndType(uri, "application/vnd.android.package-archive")
                    addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
                    addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
                }
                mainHandler.post {
                    activity.startActivity(installIntent)
                }
                onResult(true, null)
            } catch (e: Exception) {
                onResult(false, "Download error: ${e.message}")
            }
        }
    }
}
