package org.openks01.companion

import android.app.AlertDialog
import android.view.Gravity
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.widget.HorizontalScrollView
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.SeekBar
import android.widget.Switch
import android.widget.TextView
import android.widget.Toast

internal data class WidgetSlot(
    var type: Int,
    var x: Int,
    var y: Int,
    var flags: Int
)

internal object WidgetsData {
    val typeNames = arrayOf(
        "None", "Clock", "Rate", "Bit Depth", "Volume", "Temp",
        "Preset", "Filter", "Vol Curve", "Mini VU", "Now Playing", "PEQ State", "Mode", "Signal Path"
    )

    var items: MutableList<WidgetSlot> = presetClockRate().toMutableList()
    var activeIdx: Int = 0

    fun presetClockRate(): List<WidgetSlot> = listOf(
        WidgetSlot(1, 2, 2, 1),
        WidgetSlot(2, 76, 0, 0),
        WidgetSlot(3, 108, 0, 0),
        WidgetSlot(4, 76, 10, 0),
        WidgetSlot(5, 108, 10, 0),
        WidgetSlot(6, 2, 24, 0)
    )

    fun presetMiniStudio(): List<WidgetSlot> = listOf(
        WidgetSlot(2, 2, 0, 0),
        WidgetSlot(3, 34, 0, 0),
        WidgetSlot(1, 96, 0, 0),
        WidgetSlot(9, 2, 10, 0),
        WidgetSlot(4, 72, 10, 1),
        WidgetSlot(13, 2, 23, 0)
    )

    fun presetFullTelemetry(): List<WidgetSlot> = listOf(
        WidgetSlot(1, 2, 0, 2),
        WidgetSlot(5, 104, 0, 0),
        WidgetSlot(2, 2, 9, 0),
        WidgetSlot(3, 36, 9, 0),
        WidgetSlot(7, 64, 9, 0),
        WidgetSlot(11, 2, 18, 0),
        WidgetSlot(8, 52, 18, 0),
        WidgetSlot(4, 96, 18, 0)
    )
}

internal fun MainActivity.showWidgetsDialog() {
    val d = this
    val scroll = ScrollView(d)
    val wrap = LinearLayout(d).apply {
        orientation = LinearLayout.VERTICAL
        setBackgroundColor(Palette.SURFACE)
        setPadding(dp(14), dp(12), dp(14), dp(12))
    }

    fun chip(label: String, active: Boolean = false, onClick: () -> Unit): TextView = TextView(d).apply {
        text = label
        textSize = 11.5f
        gravity = Gravity.CENTER
        setPadding(dp(10), dp(7), dp(10), dp(7))
        setTextColor(if (active) Palette.BG else Palette.TEXT)
        background = roundedBox(if (active) Palette.ACCENT else Palette.SURFACE_ALT, Palette.HAIRLINE, radiusDp = 8)
        setOnClickListener { onClick() }
    }

    val slotRow = LinearLayout(d).apply { orientation = LinearLayout.HORIZONTAL }
    val editorBox = LinearLayout(d).apply { orientation = LinearLayout.VERTICAL }

    fun rebuildEditor() {
        slotRow.removeAllViews()
        editorBox.removeAllViews()
        if (WidgetsData.items.isEmpty()) WidgetsData.items.add(WidgetSlot(1, 4, 0, 1))
        WidgetsData.activeIdx = WidgetsData.activeIdx.coerceIn(0, WidgetsData.items.lastIndex)

        WidgetsData.items.forEachIndexed { idx, w ->
            val sel = idx == WidgetsData.activeIdx
            val lbl = "#${idx + 1} ${WidgetsData.typeNames.getOrElse(w.type) { "None" }}"
            slotRow.addView(chip(lbl, sel) {
                WidgetsData.activeIdx = idx
                rebuildEditor()
            }, LinearLayout.LayoutParams(WRAP_CONTENT, WRAP_CONTENT).apply { rightMargin = dp(6) })
        }

        val w = WidgetsData.items[WidgetsData.activeIdx]
        val typeRow = TextView(d).apply {
            text = "Type: ${WidgetsData.typeNames.getOrElse(w.type) { "None" }}  (tap to change)"
            textSize = 13f
            setTextColor(Palette.ACCENT)
            setPadding(dp(10), dp(10), dp(10), dp(10))
            background = roundedBox(Palette.SURFACE_ALT, Palette.HAIRLINE, radiusDp = 8)
            setOnClickListener {
                showChoiceSheet("Widget Type", WidgetsData.typeNames, w.type) { pos ->
                    w.type = pos
                    rebuildEditor()
                }
            }
        }
        editorBox.addView(typeRow, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { bottomMargin = dp(10) })

        val xTv = TextView(d).apply { text = "X Position: ${w.x}"; setTextColor(Palette.TEXT); textSize = 12.5f }
        val xSb = SeekBar(d).apply {
            max = 120
            progress = w.x.coerceIn(0, 120)
            setOnSeekBarChangeListener(object : SeekBar.OnSeekBarChangeListener {
                override fun onProgressChanged(s: SeekBar?, p: Int, f: Boolean) { w.x = p; xTv.text = "X Position: $p" }
                override fun onStartTrackingTouch(s: SeekBar?) {}
                override fun onStopTrackingTouch(s: SeekBar?) {}
            })
        }
        editorBox.addView(xTv)
        editorBox.addView(xSb, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { bottomMargin = dp(8) })

        val pTv = TextView(d).apply { text = "Y Position: ${w.y} px"; setTextColor(Palette.TEXT); textSize = 12.5f }
        val pSb = SeekBar(d).apply {
            max = 31
            progress = w.y.coerceIn(0, 31)
            setOnSeekBarChangeListener(object : SeekBar.OnSeekBarChangeListener {
                override fun onProgressChanged(s: SeekBar?, p: Int, f: Boolean) { w.y = p; pTv.text = "Y Position: $p px" }
                override fun onStartTrackingTouch(s: SeekBar?) {}
                override fun onStopTrackingTouch(s: SeekBar?) {}
            })
        }
        editorBox.addView(pTv)
        editorBox.addView(pSb, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { bottomMargin = dp(8) })

        val swBig = Switch(d).apply {
            text = "2x Size"
            isChecked = (w.flags and 1) != 0
            setTextColor(Palette.TEXT)
            styleFlatSwitch(this)
            setOnCheckedChangeListener { _, c ->
                w.flags = if (c) w.flags or 1 else w.flags and 1.inv()
                styleFlatSwitch(this)
            }
        }
        editorBox.addView(swBig, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { bottomMargin = dp(4) })

        if (w.type == 1) {
            val swSec = Switch(d).apply {
                text = "Show Seconds (HH:MM:SS)"
                isChecked = (w.flags and 2) != 0
                setTextColor(Palette.TEXT)
                styleFlatSwitch(this)
                setOnCheckedChangeListener { _, c ->
                    w.flags = if (c) w.flags or 2 else w.flags and 2.inv()
                    styleFlatSwitch(this)
                }
            }
            editorBox.addView(swSec)
        }
    }

    val presetScroll = HorizontalScrollView(d).apply { isHorizontalScrollBarEnabled = false }
    val presetRow = LinearLayout(d).apply { orientation = LinearLayout.HORIZONTAL }
    listOf(
        "Clock + Rate" to { WidgetsData.presetClockRate() },
        "Mini Studio" to { WidgetsData.presetMiniStudio() },
        "Full Telemetry" to { WidgetsData.presetFullTelemetry() }
    ).forEach { (lbl, gen) ->
        presetRow.addView(chip(lbl) {
            WidgetsData.items = gen().toMutableList()
            WidgetsData.activeIdx = 0
            rebuildEditor()
        }, LinearLayout.LayoutParams(WRAP_CONTENT, WRAP_CONTENT).apply { rightMargin = dp(6) })
    }
    presetRow.addView(chip("+ Add") {
        if (WidgetsData.items.size < 8) {
            WidgetsData.items.add(WidgetSlot(1, 4, 0, 0))
            WidgetsData.activeIdx = WidgetsData.items.lastIndex
            rebuildEditor()
        }
    }, LinearLayout.LayoutParams(WRAP_CONTENT, WRAP_CONTENT).apply { rightMargin = dp(6) })
    presetRow.addView(chip("Delete") {
        if (WidgetsData.items.size > 1) {
            WidgetsData.items.removeAt(WidgetsData.activeIdx)
            WidgetsData.activeIdx = WidgetsData.activeIdx.coerceAtMost(WidgetsData.items.lastIndex)
            rebuildEditor()
        }
    })
    presetScroll.addView(presetRow)
    wrap.addView(presetScroll, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { bottomMargin = dp(10) })

    val slotScroll = HorizontalScrollView(d).apply { isHorizontalScrollBarEnabled = false }
    slotScroll.addView(slotRow)
    wrap.addView(slotScroll, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { bottomMargin = dp(10) })
    wrap.addView(editorBox)

    rebuildEditor()
    scroll.addView(wrap)
    AlertDialog.Builder(d)
        .setTitle("Customizable Widgets & Clock (FW v58+)")
        .setView(scroll)
        .setPositiveButton("Upload to DAC") { _, _ ->
            val snap = WidgetsData.items.map { it.copy() }
            Ks01Service.usbExec.execute {
                val ok = hid.setWidgets(snap)
                Thread.sleep(25)
                val tok = ok && hid.setTimeNow()
                if (tok) {
                    runOnUiThread {
                        oledMode = 8
                        oledEnabled = true
                        sendOledAsync()
                        refreshOledPreviewTiles()
                    }
                }
                runOnUiThread {
                    Toast.makeText(d, if (tok) "Uploaded ${snap.size} widgets + synced clock" else "Upload failed", Toast.LENGTH_SHORT).show()
                }
            }
        }
        .setNeutralButton("Sync Clock") { _, _ ->
            Ks01Service.usbExec.execute {
                val ok = hid.setTimeNow()
                runOnUiThread {
                    Toast.makeText(d, if (ok) "Synced phone clock to DAC" else "Clock sync failed", Toast.LENGTH_SHORT).show()
                }
            }
        }
        .setNegativeButton("Close", null)
        .show()
}
