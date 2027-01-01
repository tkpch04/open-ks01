use crate::peq::{total_response_db, BandType, PeqBand, NUM_BANDS};
use crate::theme;
use eframe::egui::{self, Align2, Color32, FontId, Pos2, Rect, Rounding, Stroke, Vec2};

const MIN_FONT: f32 = 12.0;
const SHARED_DB_MIN: f64 = -15.0;
const SHARED_DB_MAX: f64 = 15.0;

fn plot_frame(p: &egui::Painter, rect: Rect, dimmed: bool) -> Rect {
    let bg = theme::bg();
    let border = if dimmed {
        theme::blend(bg, theme::hairline(), 0.7)
    } else {
        theme::hairline()
    };
    p.rect_filled(rect, Rounding::same(2.0), bg);
    p.rect_stroke(rect, Rounding::same(2.0), Stroke::new(1.0_f32, border));
    rect.shrink2(Vec2::new(6.0, 5.0))
}

fn backed_label(p: &egui::Painter, pos: Pos2, align: Align2, txt: &str, size: f32, fg: Color32) {
    let bg = theme::bg();
    let galley = p.layout_no_wrap(txt.to_string(), FontId::proportional(size.max(MIN_FONT)), fg);
    let r = align.anchor_size(pos, galley.size()).expand2(Vec2::new(2.0, 0.5));
    p.rect_filled(r, Rounding::same(1.0), bg);
    p.galley(align.anchor_size(pos, galley.size()).min, galley, fg);
}

fn stamp_setting_tag(p: &egui::Painter, outer: Rect) {
    backed_label(
        p,
        Pos2::new(outer.right() - 4.0, outer.top() + 3.0),
        Align2::RIGHT_TOP,
        "Setting",
        MIN_FONT,
        theme::dim(),
    );
}

/// 1. Stereo Width: simple before (In) / after (Out) horizontal stereo spread
pub fn draw_width_visual(p: &egui::Painter, rect: Rect, width_pct: u8, dimmed: bool) {
    let inner = plot_frame(p, rect, dimmed);
    let grid = theme::blend(theme::bg(), theme::hairline(), 0.55);
    let ink = if dimmed { theme::dim() } else { theme::text() };
    let acc = if dimmed { theme::dim() } else { theme::accent() };

    let top = inner.top() + 18.0;
    let bot = inner.bottom() - 8.0;
    let lbl_w = 28.0_f32;
    let x0 = inner.left() + lbl_w;
    let x1 = inner.right() - 6.0;
    let cx = (x0 + x1) * 0.5;
    let half_max = ((x1 - x0) * 0.44).max(14.0);
    let nom_half = half_max * 0.5;

    let y_in = top + (bot - top) * 0.30;
    let y_out = top + (bot - top) * 0.74;

    // Subtle vertical guides for center and nominal 100% L/R positions
    p.line_segment([Pos2::new(cx, top), Pos2::new(cx, bot)], Stroke::new(1.0_f32, grid));
    p.line_segment([Pos2::new(cx - nom_half, top + 4.0), Pos2::new(cx - nom_half, bot - 4.0)], Stroke::new(1.0_f32, grid));
    p.line_segment([Pos2::new(cx + nom_half, top + 4.0), Pos2::new(cx + nom_half, bot - 4.0)], Stroke::new(1.0_f32, grid));

    // Row 1: Before (In = 100% stereo)
    backed_label(p, Pos2::new(inner.left(), y_in), Align2::LEFT_CENTER, "In", MIN_FONT, theme::dim());
    p.line_segment([Pos2::new(x0, y_in), Pos2::new(x1, y_in)], Stroke::new(1.0_f32, theme::hairline()));
    p.line_segment([Pos2::new(cx - nom_half, y_in), Pos2::new(cx + nom_half, y_in)], Stroke::new(3.0_f32, theme::dim()));
    p.circle_filled(Pos2::new(cx - nom_half, y_in), 3.5, theme::dim());
    p.circle_filled(Pos2::new(cx + nom_half, y_in), 3.5, theme::dim());
    backed_label(p, Pos2::new(cx - nom_half, y_in - 8.0), Align2::CENTER_BOTTOM, "L", MIN_FONT, theme::dim());
    backed_label(p, Pos2::new(cx + nom_half, y_in - 8.0), Align2::CENTER_BOTTOM, "R", MIN_FONT, theme::dim());

    // Row 2: After (Out = scaled by width_pct)
    let out_half = (width_pct as f32 / 200.0).clamp(0.0, 1.0) * half_max;
    let out_col = if width_pct == 100 { ink } else { acc };
    backed_label(p, Pos2::new(inner.left(), y_out), Align2::LEFT_CENTER, "Out", MIN_FONT, ink);
    p.line_segment([Pos2::new(x0, y_out), Pos2::new(x1, y_out)], Stroke::new(1.0_f32, theme::hairline()));
    if out_half >= 2.0 {
        p.line_segment([Pos2::new(cx - out_half, y_out), Pos2::new(cx + out_half, y_out)], Stroke::new(3.5_f32, out_col));
        p.circle_filled(Pos2::new(cx - out_half, y_out), 4.0, out_col);
        p.circle_filled(Pos2::new(cx + out_half, y_out), 4.0, out_col);
        backed_label(p, Pos2::new(cx - out_half, y_out + 8.0), Align2::CENTER_TOP, "L", MIN_FONT, ink);
        backed_label(p, Pos2::new(cx + out_half, y_out + 8.0), Align2::CENTER_TOP, "R", MIN_FONT, ink);
    } else {
        p.circle_filled(Pos2::new(cx, y_out), 4.5, out_col);
        backed_label(p, Pos2::new(cx, y_out + 8.0), Align2::CENTER_TOP, "M", MIN_FONT, ink);
    }

    stamp_setting_tag(p, rect);
}

/// 2. Preamp + Balance: center-zero Preamp track & center-zero Balance slider (not level bars)
pub fn draw_preamp_bal_visual(
    p: &egui::Painter,
    rect: Rect,
    preamp_db: f32,
    auto_trim_db: Option<f32>,
    auto_hr: bool,
    balance_db: f32,
    dimmed: bool,
) {
    let inner = plot_frame(p, rect, dimmed);
    let ink = if dimmed { theme::dim() } else { theme::text() };
    let acc = if dimmed { theme::dim() } else { theme::accent() };
    let rail_bg = theme::blend(theme::bg(), theme::text(), 0.08);
    let line = theme::hairline();

    let x0 = inner.left() + 4.0;
    let x1 = inner.right() - 4.0;
    let bw = (x1 - x0).max(20.0);

    // Upper: Preamp (-12..+6 dB) center-zero slider visual
    let pre_lbl_y = inner.top() + 18.0;
    let pre_y = pre_lbl_y + 24.0;
    let pre_to_x = |db: f32| x0 + ((db.clamp(-12.0, 6.0) + 12.0) / 18.0) * bw;
    let x_pre_0 = pre_to_x(0.0);
    let x_pre = pre_to_x(preamp_db);

    backed_label(p, Pos2::new(x0, pre_lbl_y), Align2::LEFT_TOP, "Preamp", MIN_FONT, theme::dim());
    let pre_rail = Rect::from_min_max(Pos2::new(x0, pre_y - 2.5), Pos2::new(x1, pre_y + 2.5));
    p.rect_filled(pre_rail, Rounding::same(2.0), rail_bg);
    p.rect_stroke(pre_rail, Rounding::same(2.0), Stroke::new(1.0_f32, line));
    p.line_segment([Pos2::new(x_pre_0, pre_y - 7.0), Pos2::new(x_pre_0, pre_y + 7.0)], Stroke::new(1.2_f32, theme::dim()));
    if (x_pre - x_pre_0).abs() > 0.5 {
        let fill = Rect::from_min_max(Pos2::new(x_pre.min(x_pre_0), pre_y - 2.5), Pos2::new(x_pre.max(x_pre_0), pre_y + 2.5));
        p.rect_filled(fill, Rounding::same(1.5), acc);
    }
    let pre_cap = Rect::from_center_size(Pos2::new(x_pre, pre_y), Vec2::new(7.0, 14.0));
    p.rect_filled(pre_cap, Rounding::same(1.5), theme::surface());
    p.rect_stroke(pre_cap, Rounding::same(1.5), Stroke::new(1.2_f32, ink));

    if auto_hr {
        if let Some(trim) = auto_trim_db {
            if trim < -0.05 {
                let xt = pre_to_x(trim);
                p.line_segment([Pos2::new(xt, pre_y - 8.0), Pos2::new(xt, pre_y + 8.0)], Stroke::new(1.6_f32, theme::warn_col()));
            }
        }
    }

    // Lower: Single center-zero Balance slider (-30 L .. 0 C .. +30 R)
    let bal_lbl_y = inner.top() + inner.height() * 0.56;
    let bal_y = bal_lbl_y + 24.0;
    let bx0 = x0 + 16.0;
    let bx1 = x1 - 16.0;
    let bal_w = (bx1 - bx0).max(20.0);
    let bal_to_x = |db: f32| bx0 + ((db.clamp(-30.0, 30.0) + 30.0) / 60.0) * bal_w;
    let x_bal_0 = bal_to_x(0.0);
    let x_bal = bal_to_x(balance_db);

    backed_label(p, Pos2::new(x0, bal_lbl_y), Align2::LEFT_TOP, "Balance", MIN_FONT, theme::dim());
    backed_label(p, Pos2::new(x0, bal_y), Align2::LEFT_CENTER, "L", MIN_FONT, if balance_db >= 29.5 { theme::dim() } else { ink });
    backed_label(p, Pos2::new(x1, bal_y), Align2::RIGHT_CENTER, "R", MIN_FONT, if balance_db <= -29.5 { theme::dim() } else { ink });

    let bal_rail = Rect::from_min_max(Pos2::new(bx0, bal_y - 2.5), Pos2::new(bx1, bal_y + 2.5));
    p.rect_filled(bal_rail, Rounding::same(2.0), rail_bg);
    p.rect_stroke(bal_rail, Rounding::same(2.0), Stroke::new(1.0_f32, line));
    p.line_segment([Pos2::new(x_bal_0, bal_y - 7.0), Pos2::new(x_bal_0, bal_y + 7.0)], Stroke::new(1.2_f32, theme::dim()));

    if (x_bal - x_bal_0).abs() > 0.5 {
        let fill = Rect::from_min_max(Pos2::new(x_bal.min(x_bal_0), bal_y - 2.5), Pos2::new(x_bal.max(x_bal_0), bal_y + 2.5));
        p.rect_filled(fill, Rounding::same(1.5), acc);
    }
    let bal_cap = Rect::from_center_size(Pos2::new(x_bal, bal_y), Vec2::new(7.0, 14.0));
    p.rect_filled(bal_cap, Rounding::same(1.5), theme::surface());
    p.rect_stroke(bal_cap, Rounding::same(1.5), Stroke::new(1.2_f32, if balance_db.abs() >= 0.05 { acc } else { ink }));

    stamp_setting_tag(p, rect);
}

fn draw_shared_freq_db_grid(p: &egui::Painter, inner: Rect, freq_ticks: &[(f64, &str)]) -> Rect {
    let bg = theme::bg();
    let grid = theme::blend(bg, theme::hairline(), 0.55);
    let zero_col = theme::blend(theme::hairline(), theme::text(), 0.28);

    // Reserve clean gutter on left for "+12 / 0 / -12" dB labels and bottom for freq labels
    let plot = Rect::from_min_max(
        Pos2::new(inner.left() + 30.0, inner.top() + 16.0),
        Pos2::new(inner.right() - 2.0, inner.bottom() - 15.0),
    );
    let f_min = 20.0_f64.log10();
    let f_max = 20_000.0_f64.log10();
    let fx = |f: f64| plot.left() + (((f.log10() - f_min) / (f_max - f_min)).clamp(0.0, 1.0) as f32) * plot.width();
    let dy = |db: f64| plot.top() + (((SHARED_DB_MAX - db) / (SHARED_DB_MAX - SHARED_DB_MIN)).clamp(0.0, 1.0) as f32) * plot.height();

    for &(f, lbl) in freq_ticks {
        let x = fx(f);
        p.line_segment([Pos2::new(x, plot.top()), Pos2::new(x, plot.bottom())], Stroke::new(1.0_f32, grid));
        backed_label(p, Pos2::new(x, inner.bottom()), Align2::CENTER_BOTTOM, lbl, MIN_FONT, theme::dim());
    }
    for &(db, lbl) in &[(12.0, "+12"), (0.0, "0"), (-12.0, "-12")] {
        let y = dy(db);
        p.line_segment([Pos2::new(plot.left(), y), Pos2::new(plot.right(), y)], Stroke::new(1.0_f32, if db == 0.0 { zero_col } else { grid }));
        backed_label(p, Pos2::new(plot.left() - 3.0, y), Align2::RIGHT_CENTER, lbl, MIN_FONT, theme::dim());
    }
    plot
}

/// 3. Parametric EQ live response curve on shared -15..+15 dB scale
pub fn draw_peq_visual(
    p: &egui::Painter,
    rect: Rect,
    bands: &[PeqBand; NUM_BANDS],
    preamp_db: f32,
    peq_on: bool,
    has_lr_split: bool,
    dimmed: bool,
) {
    let inner = plot_frame(p, rect, dimmed);
    let plot = draw_shared_freq_db_grid(p, inner, &[(100.0, "100"), (1000.0, "1k"), (10_000.0, "10k")]);
    let ink = if dimmed { theme::dim() } else { theme::text() };
    let acc = if dimmed { theme::dim() } else { theme::accent() };

    let f_min = 20.0_f64.log10();
    let f_max = 20_000.0_f64.log10();
    let dy = |db: f64| plot.top() + (((SHARED_DB_MAX - db) / (SHARED_DB_MAX - SHARED_DB_MIN)).clamp(0.0, 1.0) as f32) * plot.height();

    if preamp_db.abs() >= 0.05 {
        let yp = dy(preamp_db as f64);
        let mut x = plot.left();
        while x < plot.right() {
            p.line_segment([Pos2::new(x, yp), Pos2::new((x + 4.0).min(plot.right()), yp)], Stroke::new(1.0_f32, theme::dim()));
            x += 8.0;
        }
    }

    let steps = (plot.width() as usize / 2).clamp(40, 180);
    let sample_curve = |filter_ch: Option<u8>| -> Vec<Pos2> {
        let mut filtered = *bands;
        if let Some(ch) = filter_ch {
            for b in &mut filtered {
                if b.ch != 0 && b.ch != ch {
                    b.kind = BandType::Bypass;
                }
            }
        }
        (0..=steps)
            .map(|s| {
                let t = s as f64 / steps as f64;
                let f = 10.0_f64.powf(f_min + t * (f_max - f_min));
                let db = total_response_db(&filtered, preamp_db, peq_on || dimmed, f);
                Pos2::new(plot.left() + t as f32 * plot.width(), dy(db))
            })
            .collect()
    };

    if has_lr_split {
        p.add(egui::Shape::line(sample_curve(Some(1)), Stroke::new(1.8_f32, ink)));
        p.add(egui::Shape::line(sample_curve(Some(2)), Stroke::new(1.8_f32, acc)));
        backed_label(p, Pos2::new(inner.left() + 2.0, inner.top()), Align2::LEFT_TOP, "L / R", MIN_FONT, ink);
    } else {
        p.add(egui::Shape::line(sample_curve(None), Stroke::new(2.0_f32, ink)));
        backed_label(p, Pos2::new(inner.left() + 2.0, inner.top()), Align2::LEFT_TOP, "dB", MIN_FONT, theme::dim());
    }

    stamp_setting_tag(p, rect);
}

/// 4. ISO 226 Loudness curve on the SAME shared -15..+15 dB scale as EQ
pub fn draw_loudness_visual(
    p: &egui::Painter,
    rect: Rect,
    loudness_pct: u8,
    last_atten: Option<u8>,
    dimmed: bool,
) {
    let inner = plot_frame(p, rect, dimmed);
    let plot = draw_shared_freq_db_grid(p, inner, &[(90.0, "90"), (1000.0, "1k"), (8000.0, "8k")]);
    let ink = if dimmed { theme::dim() } else { theme::text() };
    let acc = if dimmed { theme::dim() } else { theme::accent() };

    let f_min = 20.0_f64.log10();
    let f_max = 20_000.0_f64.log10();
    let dy = |db: f64| plot.top() + (((SHARED_DB_MAX - db) / (SHARED_DB_MAX - SHARED_DB_MIN)).clamp(0.0, 1.0) as f32) * plot.height();

    backed_label(p, Pos2::new(inner.left() + 2.0, inner.top()), Align2::LEFT_TOP, "dB", MIN_FONT, theme::dim());

    if let Some(atten) = last_atten {
        let att_db = if atten >= 100 { 50.0 } else { atten as f32 * 0.5 };
        let scale = ((loudness_pct as f32 / 100.0) * (att_db / 30.0)).clamp(0.0, 1.0);
        let mut bands = crate::peq::flat_bands();
        bands[0] = PeqBand { kind: BandType::LowShelf, ch: 0, freq_hz: 90.0, gain_db: 6.0 * scale, q: 0.71 };
        bands[1] = PeqBand { kind: BandType::HighShelf, ch: 0, freq_hz: 8000.0, gain_db: 2.5 * scale, q: 0.71 };
        let steps = (plot.width() as usize / 2).clamp(40, 140);
        let pts: Vec<Pos2> = (0..=steps)
            .map(|s| {
                let t = s as f64 / steps as f64;
                let f = 10.0_f64.powf(f_min + t * (f_max - f_min));
                let db = total_response_db(&bands, 0.0, true, f);
                Pos2::new(plot.left() + t as f32 * plot.width(), dy(db))
            })
            .collect();
        p.add(egui::Shape::line(pts, Stroke::new(2.0_f32, if loudness_pct > 0 { acc } else { ink })));
    } else {
        p.line_segment([Pos2::new(plot.left(), dy(0.0)), Pos2::new(plot.right(), dy(0.0))], Stroke::new(1.5_f32, theme::dim()));
        backed_label(p, plot.center(), Align2::CENTER_CENTER, "Atten: unknown", MIN_FONT, theme::dim());
    }

    stamp_setting_tag(p, rect);
}

/// 5. Crossfeed BS2B frequency response: direct vs crossfed (1st-order LPF at cutoff_hz), labeled "Settings"
#[allow(clippy::too_many_arguments)]
pub fn draw_crossfeed_visual_ex(
    p: &egui::Painter,
    rect: Rect,
    feed_pct: u8,
    cutoff_hz: u16,
    phase_flags: u8,
    mono_maker_hz: u8,
    delay_l_x10: u8,
    delay_r_x10: u8,
    dimmed: bool,
) {
    let inner = plot_frame(p, rect, dimmed);
    let plot = Rect::from_min_max(
        Pos2::new(inner.left() + 26.0, inner.top() + 18.0),
        Pos2::new(inner.right() - 8.0, inner.bottom() - 16.0),
    );
    let grid = theme::blend(theme::bg(), theme::hairline(), 0.55);
    let ink = if dimmed { theme::dim() } else { theme::text() };
    let acc = if dimmed { theme::dim() } else { theme::accent() };

    let f_min = 20.0_f64.log10();
    let f_max = 20_000.0_f64.log10();
    let db_min = -24.0_f64;
    let db_max = 6.0_f64;
    let fx = |f: f64| plot.left() + (((f.log10() - f_min) / (f_max - f_min)).clamp(0.0, 1.0) as f32) * plot.width();
    let dy = |db: f64| plot.top() + (((db_max - db) / (db_max - db_min)).clamp(0.0, 1.0) as f32) * plot.height();

    for &(f, lbl) in &[(100.0, "100"), (1000.0, "1k"), (10_000.0, "10k")] {
        let x = fx(f);
        p.line_segment([Pos2::new(x, plot.top()), Pos2::new(x, plot.bottom())], Stroke::new(1.0_f32, grid));
        backed_label(p, Pos2::new(x, inner.bottom()), Align2::CENTER_BOTTOM, lbl, MIN_FONT, theme::dim());
    }
    for &(db, lbl) in &[(0.0, "0"), (-12.0, "-12"), (-24.0, "-24")] {
        let y = dy(db);
        p.line_segment([Pos2::new(plot.left(), y), Pos2::new(plot.right(), y)], Stroke::new(1.0_f32, if db == 0.0 { theme::hairline() } else { grid }));
        backed_label(p, Pos2::new(plot.left() - 3.0, y), Align2::RIGHT_CENTER, lbl, MIN_FONT, theme::dim());
    }

    let mix = (feed_pct.min(100) as f64) * 0.01;
    let norm = 1.0 / (1.0 + mix);
    let fc = (cutoff_hz.clamp(300, 1200)) as f64;
    let steps = 72usize;
    let direct_pts: Vec<Pos2> = (0..=steps)
        .map(|s| {
            let f = 10.0_f64.powf(f_min + (s as f64 / steps as f64) * (f_max - f_min));
            let db = 20.0 * norm.max(1e-4).log10();
            Pos2::new(fx(f), dy(db))
        })
        .collect();
    p.add(egui::Shape::line(direct_pts, Stroke::new(1.8_f32, ink)));

    if mix > 0.001 {
        let xfeed_pts: Vec<Pos2> = (0..=steps)
            .map(|s| {
                let f = 10.0_f64.powf(f_min + (s as f64 / steps as f64) * (f_max - f_min));
                let lpf_mag = 1.0 / (1.0 + (f / fc) * (f / fc)).sqrt();
                let mag = (mix * lpf_mag * norm).max(1e-4);
                let db = 20.0 * mag.log10();
                Pos2::new(fx(f), dy(db))
            })
            .collect();
        p.add(egui::Shape::line(xfeed_pts, Stroke::new(2.0_f32, acc)));
    }

    let mut meta = format!("Settings | Direct / Xfeed {feed_pct}% @ {cutoff_hz} Hz");
    if mono_maker_hz >= 40 {
        meta.push_str(&format!(" | MM {mono_maker_hz}Hz"));
    }
    if (phase_flags & 0x01) != 0 { meta.push_str(" | -L"); }
    if (phase_flags & 0x02) != 0 { meta.push_str(" | -R"); }
    if delay_l_x10 > 0 || delay_r_x10 > 0 {
        meta.push_str(&format!(" | D {:.1}/{:.1}ms", delay_l_x10 as f32 / 10.0, delay_r_x10 as f32 / 10.0));
    }
    backed_label(p, Pos2::new(inner.left() + 2.0, inner.top()), Align2::LEFT_TOP, &meta, MIN_FONT, theme::dim());
}

#[allow(dead_code)]
pub fn draw_crossfeed_visual(p: &egui::Painter, rect: Rect, crossfeed_lvl: u8, dimmed: bool) {
    let pct = [0u8, 25, 40, 55][(crossfeed_lvl as usize).min(3)];
    draw_crossfeed_visual_ex(p, rect, pct, 700, 0, 0, 0, 0, dimmed);
}

/// Exact firmware soft_limit_f32 transfer function (peq_dsp.c:480)
pub fn soft_limit_transfer(x: f32) -> f32 {
    let knee = 0.95_f32;
    let ax = x.abs();
    if ax <= knee {
        return x;
    }
    let e = (ax - knee) / (1.0 - knee);
    let limited = knee + (1.0 - knee) * (e / (1.0 + e));
    if x < 0.0 { -limited } else { limited }
}

/// 6. Dynamics transfer curve: Compressor + Brickwall Limiter (dB) with live GR indicator, or Soft Clip curve
#[allow(clippy::too_many_arguments)]
pub fn draw_dynamics_visual(
    p: &egui::Painter,
    rect: Rect,
    soft_clip_on: bool,
    comp_en: bool,
    thresh_db: f32,
    ratio: f32,
    knee_db: f32,
    makeup_db: f32,
    ceil_db: f32,
    gr_db: f32,
    dimmed: bool,
) {
    if !comp_en {
        draw_softclip_visual(p, rect, soft_clip_on, dimmed);
        return;
    }

    let inner = plot_frame(p, rect, dimmed);
    let plot = Rect::from_min_max(
        Pos2::new(inner.left() + 4.0, inner.top() + 18.0),
        Pos2::new(inner.right() - 4.0, inner.bottom() - 4.0),
    );
    let grid = theme::blend(theme::bg(), theme::hairline(), 0.55);
    let acc = if dimmed { theme::dim() } else { theme::accent() };
    let warn = if dimmed { theme::dim() } else { theme::warn_col() };

    let db_min = -48.0_f32;
    let db_max = 0.0_f32;
    let tx = |db: f32| plot.left() + ((db - db_min) / (db_max - db_min)).clamp(0.0, 1.0) * plot.width();
    let ty = |db: f32| plot.bottom() - ((db - db_min) / (db_max - db_min)).clamp(0.0, 1.0) * plot.height();

    for &g in &[-36.0_f32, -24.0, -12.0] {
        p.line_segment([Pos2::new(tx(g), plot.top()), Pos2::new(tx(g), plot.bottom())], Stroke::new(1.0_f32, grid));
        p.line_segment([Pos2::new(plot.left(), ty(g)), Pos2::new(plot.right(), ty(g))], Stroke::new(1.0_f32, grid));
    }
    // 1:1 unity reference
    p.line_segment([Pos2::new(tx(db_min), ty(db_min)), Pos2::new(tx(db_max), ty(db_max))], Stroke::new(1.0_f32, theme::hairline()));

    // Threshold marker
    let xt = tx(thresh_db);
    p.line_segment([Pos2::new(xt, plot.top()), Pos2::new(xt, plot.bottom())], Stroke::new(1.0_f32, theme::blend(acc, theme::bg(), 0.55)));

    let slope = if ratio >= 19.9 { 1.0 } else { (1.0 - 1.0 / ratio.max(1.0)).clamp(0.0, 1.0) };
    let half_knee = knee_db.max(0.0) * 0.5;
    let do_ceil = ceil_db < -0.05;
    let eval_out = |in_db: f32| -> f32 {
        let over = in_db - thresh_db;
        let gr = if knee_db > 0.05 && over > -half_knee && over < half_knee {
            let x = over + half_knee;
            slope * (x * x) / (2.0 * knee_db)
        } else if over >= half_knee {
            over * slope
        } else {
            0.0
        };
        let mut out = in_db - gr + makeup_db;
        if do_ceil && out > ceil_db {
            out = ceil_db;
        }
        out.clamp(db_min, db_max)
    };

    // Brickwall ceiling line
    if do_ceil {
        let yc = ty(ceil_db);
        p.line_segment([Pos2::new(plot.left(), yc), Pos2::new(plot.right(), yc)], Stroke::new(1.0_f32, theme::blend(warn, theme::bg(), 0.50)));
    }

    let steps = 64usize;
    let pts: Vec<Pos2> = (0..=steps)
        .map(|s| {
            let in_db = db_min + (s as f32 / steps as f32) * (db_max - db_min);
            Pos2::new(tx(in_db), ty(eval_out(in_db)))
        })
        .collect();
    p.add(egui::Shape::line(pts, Stroke::new(2.0_f32, acc)));

    // Live GR indicator strip + bouncing dot on the curve
    if gr_db > 0.15 && !dimmed {
        let est_in = if slope > 0.02 {
            (thresh_db + gr_db / slope).clamp(db_min, db_max)
        } else {
            thresh_db.clamp(db_min, db_max)
        };
        let out_at = eval_out(est_in);
        let p_unity = Pos2::new(tx(est_in), ty((est_in + makeup_db).clamp(db_min, db_max)));
        let p_curve = Pos2::new(tx(est_in), ty(out_at));
        p.line_segment([p_unity, p_curve], Stroke::new(2.5_f32, warn));
        p.circle_filled(p_curve, 4.0, warn);
    }

    let rat_txt = if ratio >= 19.9 { "inf:1".to_string() } else { format!("{ratio:.1}:1") };
    let hdr = if gr_db > 0.15 && !dimmed {
        format!("Settings | {thresh_db:.0}dB {rat_txt}  GR -{gr_db:.1}dB")
    } else {
        format!("Settings | {thresh_db:.0}dB {rat_txt}")
    };
    backed_label(p, Pos2::new(inner.left() + 2.0, inner.top()), Align2::LEFT_TOP, &hdr, MIN_FONT, if gr_db > 0.15 && !dimmed { warn } else { theme::dim() });
}

/// Rolling ~4s Gain Reduction history plot (Comp GR + Dyn EQ GR)
pub fn draw_gr_history_visual(
    p: &egui::Painter,
    rect: Rect,
    history: &std::collections::VecDeque<(f64, f32, f32)>,
    now_s: f64,
    comp_en: bool,
    deess_en: bool,
) {
    let inner = plot_frame(p, rect, !comp_en && !deess_en);
    let plot = Rect::from_min_max(
        Pos2::new(inner.left() + 34.0, inner.top() + 20.0),
        Pos2::new(inner.right() - 8.0, inner.bottom() - 20.0),
    );
    let grid = theme::blend(theme::bg(), theme::hairline(), 0.55);
    let warn = theme::warn_col();
    let acc = theme::accent();
    let window_s = 4.0_f64;
    let db_max = 24.0_f32;

    for &g in &[0.0_f32, 6.0, 12.0, 18.0, 24.0] {
        let y = plot.top() + (g / db_max) * plot.height();
        p.line_segment([Pos2::new(plot.left(), y), Pos2::new(plot.right(), y)], Stroke::new(1.0_f32, if g == 0.0 { theme::hairline() } else { grid }));
        let ly = if g == 0.0 { y + 4.0 } else if g == 24.0 { y - 4.0 } else { y };
        backed_label(p, Pos2::new(plot.left() - 4.0, ly), Align2::RIGHT_CENTER, &format!("-{g:.0}"), MIN_FONT, theme::dim());
    }
    for s in 0..=4 {
        let x = plot.left() + (s as f32 / 4.0) * plot.width();
        p.line_segment([Pos2::new(x, plot.top()), Pos2::new(x, plot.bottom())], Stroke::new(1.0_f32, grid));
        let lbl = if s == 4 { "0s".to_string() } else { format!("-{}s", 4 - s) };
        let align = if s == 0 { Align2::LEFT_BOTTOM } else if s == 4 { Align2::RIGHT_BOTTOM } else { Align2::CENTER_BOTTOM };
        backed_label(p, Pos2::new(x, inner.bottom()), align, &lbl, MIN_FONT, theme::dim());
    }

    let mut comp_pts = Vec::with_capacity(history.len());
    let mut de_pts = Vec::with_capacity(history.len());
    for &(t, cgr, dgr) in history {
        let age = now_s - t;
        if (0.0..=window_s).contains(&age) {
            let x = plot.right() - ((age / window_s) as f32) * plot.width();
            comp_pts.push(Pos2::new(x, plot.top() + (cgr.clamp(0.0, db_max) / db_max) * plot.height()));
            de_pts.push(Pos2::new(x, plot.top() + (dgr.clamp(0.0, db_max) / db_max) * plot.height()));
        }
    }
    if comp_pts.len() >= 2 && comp_en {
        p.add(egui::Shape::line(comp_pts, Stroke::new(1.8_f32, warn)));
    }
    if de_pts.len() >= 2 && deess_en {
        p.add(egui::Shape::line(de_pts, Stroke::new(1.6_f32, acc)));
    }
    backed_label(p, Pos2::new(inner.left() + 2.0, inner.top()), Align2::LEFT_TOP, "GR History (4s) | Comp / Dyn EQ", MIN_FONT, theme::dim());
}

/// 6b. Soft Clip transfer curve (Input vs Output)
pub fn draw_softclip_visual(p: &egui::Painter, rect: Rect, soft_clip_on: bool, dimmed: bool) {
    let inner = plot_frame(p, rect, dimmed);
    let plot = Rect::from_min_max(
        Pos2::new(inner.left() + 4.0, inner.top() + 18.0),
        Pos2::new(inner.right() - 4.0, inner.bottom() - 4.0),
    );
    let grid = theme::blend(theme::bg(), theme::hairline(), 0.55);
    let ink = if dimmed { theme::dim() } else { theme::text() };
    let acc = if dimmed { theme::dim() } else { theme::accent() };

    let range = 1.4_f32;
    let ix = |v: f32| plot.left() + ((v + range) / (2.0 * range)).clamp(0.0, 1.0) * plot.width();
    let oy = |v: f32| plot.bottom() - ((v + range) / (2.0 * range)).clamp(0.0, 1.0) * plot.height();

    p.line_segment([Pos2::new(ix(0.0), plot.top()), Pos2::new(ix(0.0), plot.bottom())], Stroke::new(1.0_f32, grid));
    p.line_segment([Pos2::new(plot.left(), oy(0.0)), Pos2::new(plot.right(), oy(0.0))], Stroke::new(1.0_f32, grid));
    p.line_segment([Pos2::new(plot.left(), oy(1.0)), Pos2::new(plot.right(), oy(1.0))], Stroke::new(1.0_f32, grid));
    p.line_segment([Pos2::new(plot.left(), oy(-1.0)), Pos2::new(plot.right(), oy(-1.0))], Stroke::new(1.0_f32, grid));
    p.line_segment([Pos2::new(ix(-range), oy(-range)), Pos2::new(ix(range), oy(range))], Stroke::new(1.0_f32, theme::hairline()));

    let steps = 64usize;
    let pts: Vec<Pos2> = (0..=steps)
        .map(|s| {
            let x = -range + (s as f32 / steps as f32) * (2.0 * range);
            let y = if soft_clip_on {
                soft_limit_transfer(x)
            } else {
                x.clamp(-1.0, 1.0)
            };
            Pos2::new(ix(x), oy(y))
        })
        .collect();
    p.add(egui::Shape::line(pts, Stroke::new(2.0_f32, if soft_clip_on { acc } else { ink })));

    backed_label(
        p,
        Pos2::new(inner.left() + 2.0, inner.top()),
        Align2::LEFT_TOP,
        if soft_clip_on { "Knee 0.95" } else { "Hard 1.0" },
        MIN_FONT,
        theme::dim(),
    );
    stamp_setting_tag(p, rect);
}

/// Real measured Windows endpoint stereo peak meter (IAudioMeterInformation)
pub fn draw_os_peak_meter(p: &egui::Painter, rect: Rect, peak_lr: Option<(f32, f32)>) {
    let caption = if peak_lr.is_some() {
        "Meter: Windows output"
    } else {
        "Meter: unknown"
    };
    draw_os_peak_meter_ex(p, rect, peak_lr, None, caption, None);
}

pub fn draw_os_peak_meter_ex(
    p: &egui::Painter,
    rect: Rect,
    peak_lr: Option<(f32, f32)>,
    hold_lr: Option<(f32, f32)>,
    caption: &str,
    empty_note: Option<&str>,
) {
    let bg = theme::bg();
    let line = theme::hairline();
    let rail_bg = theme::blend(bg, theme::text(), 0.08);

    p.rect_filled(rect, Rounding::same(2.0), bg);
    p.rect_stroke(rect, Rounding::same(2.0), Stroke::new(1.0_f32, line));

    let inner = rect.shrink2(Vec2::new(6.0, 4.0));
    let header_h = 15.0_f32;
    p.text(
        Pos2::new(inner.left(), inner.top()),
        Align2::LEFT_TOP,
        caption,
        FontId::proportional(MIN_FONT),
        theme::dim(),
    );

    let Some((pl, pr)) = peak_lr else {
        if let Some(note) = empty_note {
            p.text(
                Pos2::new(inner.center().x, inner.top() + header_h + (inner.height() - header_h) * 0.5),
                Align2::CENTER_CENTER,
                note,
                FontId::proportional(MIN_FONT),
                theme::dim(),
            );
        }
        return;
    };

    let lin_to_norm = |v: f32| -> f32 {
        if v <= 1e-4 {
            0.0
        } else {
            ((20.0 * v.log10() + 48.0) / 48.0).clamp(0.0, 1.0)
        }
    };

    let bar_x0 = inner.left() + 16.0;
    let bar_x1 = inner.right() - 2.0;
    let bar_w = (bar_x1 - bar_x0).max(20.0);
    let tick_h = 14.0_f32;
    let avail_h = (inner.height() - header_h - tick_h).max(16.0);
    let bar_h = ((avail_h - 4.0) * 0.5).clamp(6.0, 11.0);

    let holds = hold_lr.map(|(hl, hr)| [hl, hr]);
    for (idx, (lbl, pk)) in [("L", pl), ("R", pr)].iter().enumerate() {
        let y = inner.top() + header_h + 2.0 + (idx as f32) * (bar_h + 4.0);
        p.text(
            Pos2::new(inner.left(), y + bar_h * 0.5),
            Align2::LEFT_CENTER,
            *lbl,
            FontId::proportional(MIN_FONT),
            theme::dim(),
        );
        let r = Rect::from_min_size(Pos2::new(bar_x0, y), Vec2::new(bar_w, bar_h));
        p.rect_filled(r, Rounding::same(1.0), rail_bg);
        p.rect_stroke(r, Rounding::same(1.0), Stroke::new(1.0_f32, line));

        let n = lin_to_norm(*pk);
        if n > 0.005 {
            let col = if *pk >= 0.98 { theme::danger_col() } else { theme::accent() };
            let fill = Rect::from_min_size(Pos2::new(bar_x0, y), Vec2::new(bar_w * n, bar_h));
            p.rect_filled(fill, Rounding::same(1.0), col);
        }
        if let Some(h_arr) = holds {
            let hn = lin_to_norm(h_arr[idx]);
            if hn > 0.01 {
                let hx = bar_x0 + (bar_w * hn).min(bar_w - 1.5);
                let hcol = if h_arr[idx] >= 0.98 { theme::danger_col() } else { theme::text() };
                p.line_segment(
                    [Pos2::new(hx, y + 0.5), Pos2::new(hx, y + bar_h - 0.5)],
                    Stroke::new(2.0_f32, hcol),
                );
            }
        }
    }

    let ty = inner.bottom();
    for &(db, lbl) in &[(-48.0_f32, "-48"), (-24.0, "-24"), (-12.0, "-12"), (0.0, "0 dB")] {
        let frac = ((db + 48.0) / 48.0).clamp(0.0, 1.0);
        let x = bar_x0 + frac * bar_w;
        let align = if db == -48.0 {
            Align2::LEFT_BOTTOM
        } else if db == 0.0 {
            Align2::RIGHT_BOTTOM
        } else {
            Align2::CENTER_BOTTOM
        };
        p.text(Pos2::new(x, ty), align, lbl, FontId::proportional(MIN_FONT), theme::dim());
    }
}
