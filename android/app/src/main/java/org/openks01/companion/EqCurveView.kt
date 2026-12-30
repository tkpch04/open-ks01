package org.openks01.companion

import android.content.Context
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.DashPathEffect
import android.graphics.Paint
import android.graphics.Path
import android.graphics.Typeface
import android.view.MotionEvent
import android.view.ScaleGestureDetector
import android.view.View
import kotlin.math.abs
import kotlin.math.hypot
import kotlin.math.roundToInt

class EqCurveView(context: Context) : View(context) {
    var bands: Array<PeqBand> = PeqDefaults.flatBands()
    var visibleBands: Int = 10
    var preampDb: Float = 0f
    var peqEnabled: Boolean = true
    var selectedBand: Int = 0
    var onBandDragged: ((idx: Int, band: PeqBand, finished: Boolean) -> Unit)? = null
    var onBandSelected: ((idx: Int) -> Unit)? = null

    private var draggingIdx: Int = -1
    private var lastSendMs = 0L
    private var lastTapIdx: Int = -1
    private var lastTapMs = 0L
    private var downX = 0f
    private var downY = 0f
    private var moved = false
    private var pinching = false
    private var pinchStartQ = 1.41f

    private val dp = resources.displayMetrics.density
    private val padTop = 14f * dp
    private val padBottom = 22f * dp
    private val padLeft = 0f
    private val padRight = 0f

    private val bgPaint = Paint().apply { color = Palette.BG }
    private val gridPaint = Paint().apply { color = Color.parseColor("#1D1D1D"); strokeWidth = 1f * dp }
    private val zeroPaint = Paint().apply { color = Color.parseColor("#383838"); strokeWidth = 1.2f * dp }
    private val preampLinePaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        color = Color.parseColor("#6A6A6A")
        strokeWidth = 1.2f * dp
        style = Paint.Style.STROKE
        pathEffect = DashPathEffect(floatArrayOf(5f * dp, 4f * dp), 0f)
    }
    private val eqOnlyPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        color = Color.parseColor("#3E3E3E")
        strokeWidth = 1.2f * dp
        style = Paint.Style.STROKE
        pathEffect = DashPathEffect(floatArrayOf(3f * dp, 3f * dp), 0f)
    }
    private val selBandCurvePaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        color = Color.parseColor("#664700")
        strokeWidth = 1.4f * dp
        style = Paint.Style.STROKE
    }
    private val selBandFillPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        color = Color.argb(26, 255, 176, 0)
        style = Paint.Style.FILL
    }
    private val totalCurvePaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        color = Palette.TEXT
        strokeWidth = 2.2f * dp
        style = Paint.Style.STROKE
        strokeCap = Paint.Cap.ROUND
        strokeJoin = Paint.Join.ROUND
    }
    private val nodePaint = Paint(Paint.ANTI_ALIAS_FLAG).apply { style = Paint.Style.FILL }
    private val nodeStrokePaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        color = Palette.ACCENT
        strokeWidth = 1.6f * dp
        style = Paint.Style.STROKE
    }
    private val labelPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        color = Palette.SECONDARY
        textSize = 10f * dp
        typeface = Typeface.SANS_SERIF
        fontFeatureSettings = "tnum"
    }
    private val hudPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        color = Palette.ACCENT
        textSize = 12f * dp
        typeface = Typeface.create("sans-serif-medium", Typeface.NORMAL)
        fontFeatureSettings = "tnum"
        textAlign = Paint.Align.RIGHT
    }

    private val totalPath = Path()
    private val eqOnlyPath = Path()
    private val bandPath = Path()
    private val bandFillPath = Path()

    private val scaleDetector = ScaleGestureDetector(context, object : ScaleGestureDetector.SimpleOnScaleGestureListener() {
        override fun onScaleBegin(detector: ScaleGestureDetector): Boolean {
            pinching = true
            draggingIdx = -1
            pinchStartQ = bands[selectedBand].q
            parent?.requestDisallowInterceptTouchEvent(true)
            invalidate()
            return true
        }

        override fun onScale(detector: ScaleGestureDetector): Boolean {
            val b = bands[selectedBand]
            // Spread fingers wider (scaleFactor > 1) -> wider bell -> lower Q; pinch closer -> narrower bell -> higher Q
            val factor = detector.scaleFactor.coerceIn(0.85f, 1.18f)
            val nextQ = (b.q / factor).coerceIn(0.20f, 12.0f)
            b.q = (nextQ * 100f).roundToInt() / 100f
            invalidate()
            val now = System.currentTimeMillis()
            if (now - lastSendMs >= 25L) {
                lastSendMs = now
                onBandDragged?.invoke(selectedBand, b, false)
            }
            return true
        }

        override fun onScaleEnd(detector: ScaleGestureDetector) {
            pinching = false
            parent?.requestDisallowInterceptTouchEvent(false)
            onBandDragged?.invoke(selectedBand, bands[selectedBand], true)
            invalidate()
        }
    })

    private fun plotW(): Float = (width.toFloat() - padLeft - padRight).coerceAtLeast(1f)
    private fun plotH(): Float = (height.toFloat() - padTop - padBottom).coerceAtLeast(1f)

    private fun dbToY(db: Double): Float =
        padTop + ((15.0 - db.coerceIn(-15.0, 15.0)) / 30.0).toFloat() * plotH()

    private fun yToDb(y: Float): Float =
        (15.0 - ((y - padTop) / plotH()) * 30.0).toFloat().coerceIn(-15f, 15f)

    private fun freqToX(freq: Double): Float = padLeft + PeqDefaults.freqToNorm(freq) * plotW()

    override fun onDraw(canvas: Canvas) {
        val w = width.toFloat()
        val h = height.toFloat()
        canvas.drawRect(0f, 0f, w, h, bgPaint)

        // Horizontal dB grid
        for (db in listOf(-12.0, -6.0, 0.0, 6.0, 12.0)) {
            val y = dbToY(db)
            canvas.drawLine(0f, y, w, y, if (db == 0.0) zeroPaint else gridPaint)
            if (db == 12.0 || db == 0.0 || db == -12.0) {
                labelPaint.color = Palette.SECONDARY
                labelPaint.textAlign = Paint.Align.LEFT
                val lbl = if (db > 0) "+12" else if (db < 0) "-12" else "0 dB"
                canvas.drawText(lbl, 8f * dp, y - 3f * dp, labelPaint)
            }
        }

        // Vertical log-frequency grid
        for ((f, label) in listOf(50.0 to "50", 100.0 to "100", 500.0 to "500", 1000.0 to "1k", 4000.0 to "4k", 10000.0 to "10k")) {
            val x = freqToX(f)
            canvas.drawLine(x, padTop, x, h - padBottom, gridPaint)
            labelPaint.color = Palette.SECONDARY
            labelPaint.textAlign = Paint.Align.LEFT
            canvas.drawText(label, x + 4f * dp, h - 6f * dp, labelPaint)
        }

        val y0 = dbToY(0.0)

        // Preamp offset reference baseline (clearly separates preamp shift from individual band gains)
        if (peqEnabled && abs(preampDb) >= 0.05f) {
            val yPre = dbToY(preampDb.toDouble())
            canvas.drawLine(0f, yPre, w, yPre, preampLinePaint)
            labelPaint.color = Color.parseColor("#9C9C9C")
            labelPaint.textAlign = Paint.Align.RIGHT
            canvas.drawText("PRE %+.1f dB".format(preampDb), w - 8f * dp, yPre - 3f * dp, labelPaint)
        }

        val steps = (plotW() / (3f * dp)).toInt().coerceIn(72, 160)
        val selBand = bands[selectedBand]
        val showSelBand = peqEnabled && selBand.type != BandType.BYPASS
        val showEqOnly = peqEnabled && abs(preampDb) >= 0.05f

        totalPath.reset()
        eqOnlyPath.reset()
        bandPath.reset()
        bandFillPath.reset()

        for (i in 0..steps) {
            val norm = i.toFloat() / steps
            val x = padLeft + norm * plotW()
            val f = PeqDefaults.normToFreq(norm).toDouble()
            val eqSumDb = if (peqEnabled) {
                var sum = 0.0
                for (b in bands) sum += PeqDefaults.bandResponseDb(b, f)
                sum
            } else 0.0
            val finalDb = if (peqEnabled) eqSumDb + preampDb else 0.0
            val yFinal = dbToY(finalDb)
            val yEqOnly = dbToY(eqSumDb)
            val yBand = dbToY(if (showSelBand) PeqDefaults.bandResponseDb(selBand, f) else 0.0)

            if (i == 0) {
                totalPath.moveTo(x, yFinal)
                eqOnlyPath.moveTo(x, yEqOnly)
                bandPath.moveTo(x, yBand)
                bandFillPath.moveTo(x, y0)
                bandFillPath.lineTo(x, yBand)
            } else {
                totalPath.lineTo(x, yFinal)
                eqOnlyPath.lineTo(x, yEqOnly)
                bandPath.lineTo(x, yBand)
                bandFillPath.lineTo(x, yBand)
            }
        }
        bandFillPath.lineTo(w, y0)
        bandFillPath.close()

        // 1. Selected band's own response relative to 0 dB (amber tint)
        if (showSelBand) {
            canvas.drawPath(bandFillPath, selBandFillPaint)
            canvas.drawPath(bandPath, selBandCurvePaint)
        }
        // 2. Pre-preamp EQ sum (dashed) when preamp is active so user sees exact preamp vertical shift
        if (showEqOnly) {
            canvas.drawPath(eqOnlyPath, eqOnlyPaint)
        }
        // 3. Final output curve (EQ + Preamp)
        totalCurvePaint.color = if (peqEnabled) Palette.TEXT else Color.parseColor("#555555")
        canvas.drawPath(totalPath, totalCurvePaint)

        // 4. Band nodes plotted at each band's own (Freq, Gain) relative to 0 dB
        val vis = visibleBands.coerceIn(1, bands.size)
        for (i in 0 until vis) {
            val b = bands[i]
            val nx = freqToX(b.freqHz.toDouble())
            val ny = dbToY(b.gainDb.toDouble())
            val isSel = (i == selectedBand)
            if (isSel) {
                canvas.drawCircle(nx, ny, 9.5f * dp, nodeStrokePaint)
                nodePaint.color = Palette.ACCENT
                canvas.drawCircle(nx, ny, 4.5f * dp, nodePaint)
            } else {
                val active = b.type != BandType.BYPASS && abs(b.gainDb) >= 0.05f && peqEnabled
                nodePaint.color = if (active) Palette.TEXT else Color.parseColor("#525252")
                canvas.drawCircle(nx, ny, 3.2f * dp, nodePaint)
            }
        }

        // Live Q HUD while pinching
        if (pinching) {
            canvas.drawText("B${selectedBand + 1}  Q %.2f".format(selBand.q), w - 10f * dp, padTop + 12f * dp, hudPaint)
        }
    }

    override fun onTouchEvent(event: MotionEvent): Boolean {
        scaleDetector.onTouchEvent(event)
        if (pinching || event.pointerCount > 1) {
            draggingIdx = -1
            return true
        }

        when (event.actionMasked) {
            MotionEvent.ACTION_DOWN -> {
                var best = -1
                var bestD = 30f * dp // >= 48dp diameter hit target
                val vis = visibleBands.coerceIn(1, bands.size)
                for (i in 0 until vis) {
                    val d = hypot(freqToX(bands[i].freqHz.toDouble()) - event.x, dbToY(bands[i].gainDb.toDouble()) - event.y)
                    if (d < bestD) { bestD = d; best = i }
                }
                if (best >= 0) {
                    val now = System.currentTimeMillis()
                    if (best == lastTapIdx && (now - lastTapMs) <= 320L) {
                        lastTapIdx = -1
                        selectedBand = best
                        bands[best].gainDb = 0f
                        onBandSelected?.invoke(best)
                        onBandDragged?.invoke(best, bands[best], true)
                        invalidate()
                        return true
                    }
                    lastTapIdx = best
                    lastTapMs = now
                    downX = event.x
                    downY = event.y
                    moved = false
                    draggingIdx = best
                    val changed = (selectedBand != best)
                    selectedBand = best
                    parent?.requestDisallowInterceptTouchEvent(true)
                    if (changed) onBandSelected?.invoke(best)
                    invalidate()
                    return true
                }
            }
            MotionEvent.ACTION_MOVE -> {
                if (draggingIdx >= 0) {
                    if (!moved && hypot(event.x - downX, event.y - downY) < 6f * dp) return true
                    moved = true
                    val b = bands[draggingIdx]
                    val norm = (event.x - padLeft) / plotW()
                    b.freqHz = PeqDefaults.normToFreq(norm).coerceIn(20f, 20000f)
                    b.gainDb = ((yToDb(event.y) * 10f).roundToInt() / 10f).coerceIn(-15f, 15f)
                    invalidate()
                    val now = System.currentTimeMillis()
                    if (now - lastSendMs >= 25L) {
                        lastSendMs = now
                        onBandDragged?.invoke(draggingIdx, b, false)
                    }
                    return true
                }
            }
            MotionEvent.ACTION_UP, MotionEvent.ACTION_CANCEL -> {
                if (draggingIdx >= 0) {
                    val idx = draggingIdx
                    draggingIdx = -1
                    parent?.requestDisallowInterceptTouchEvent(false)
                    if (moved) onBandDragged?.invoke(idx, bands[idx], true)
                    invalidate()
                    return true
                }
            }
        }
        return super.onTouchEvent(event)
    }
}
