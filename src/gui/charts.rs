//! Hardware-accelerated vector charts and usage meters drawn via `zgui::elements::canvas`.

use std::sync::Arc;

use zgui::canvas::zgui_color::Color;
use zgui::canvas::{Brush, ShapeBuilder};
use zgui::elements::kurbo::{self, Shape as _};
use zgui::prelude::*;

use crate::snapshot::{HISTORY_LEN, MetricKind, Snapshot};
use crate::theme::gradient_rgb;

/// Converts an 8-bit `(r, g, b)` tuple and alpha into a `zgui` sRGB [`Color`].
pub(crate) fn rgb_to_color((r, g, b): (u8, u8, u8), alpha: f32) -> Color {
    Color::srgb(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, alpha)
}

/// Draws subtle horizontal reference gridlines at 25%, 50%, and 75% height.
fn draw_grid(cx: &mut DrawCx<'_>, width: f64, height: f64) {
    let grid_color = Color::srgb(0.24, 0.30, 0.42, 0.28);
    for frac in [0.25, 0.5, 0.75] {
        let y = height * frac;
        let mut line = kurbo::BezPath::new();
        line.move_to((0.0, y));
        line.line_to((width, y));
        cx.scene.push(
            ShapeBuilder::new(line)
                .stroke(Brush::Solid(grid_color), 1.0)
                .build(),
        );
    }
}

/// Draws a single percentage series (`0.0..=100.0`) as a gradient-filled area with a crisp stroke.
fn draw_series(
    cx: &mut DrawCx<'_>,
    series: &[Option<f64>; HISTORY_LEN],
    width: f64,
    height: f64,
    rgb: (u8, u8, u8),
    fill_alpha: f32,
) {
    let pad_top = 4.0;
    let pad_bottom = 2.0;
    let usable_h = (height - pad_top - pad_bottom).max(1.0);
    let step_x = width / (HISTORY_LEN.saturating_sub(1).max(1) as f64);

    let mut points: Vec<(f64, f64)> = Vec::with_capacity(HISTORY_LEN);
    for (i, sample) in series.iter().enumerate() {
        if let Some(val) = sample {
            let x = i as f64 * step_x;
            let clamped = val.clamp(0.0, 100.0);
            let y = pad_top + usable_h * (1.0 - clamped / 100.0);
            points.push((x, y));
        }
    }

    if points.is_empty() {
        return;
    }

    if points.len() == 1 {
        let (x, y) = points[0];
        let dot = kurbo::Circle::new((x, y), 3.0).to_path(0.1);
        cx.scene.push(
            ShapeBuilder::new(dot)
                .fill(Brush::Solid(rgb_to_color(rgb, 0.95)))
                .build(),
        );
        return;
    }

    let mut stroke_path = kurbo::BezPath::new();
    stroke_path.move_to(points[0]);
    for &(x, y) in &points[1..] {
        stroke_path.line_to((x, y));
    }

    let mut area_path = stroke_path.clone();
    if let (Some(&(first_x, _)), Some(&(last_x, _))) = (points.first(), points.last()) {
        area_path.line_to((last_x, height));
        area_path.line_to((first_x, height));
        area_path.close_path();
    }

    cx.scene.push(
        ShapeBuilder::new(area_path)
            .fill(Brush::Linear {
                start: kurbo::Point::new(0.0, pad_top),
                end: kurbo::Point::new(0.0, height),
                stops: vec![
                    (0.0, rgb_to_color(rgb, fill_alpha)),
                    (1.0, rgb_to_color(rgb, 0.02)),
                ],
                repeating: false,
            })
            .build(),
    );

    cx.scene.push(
        ShapeBuilder::new(stroke_path)
            .stroke(Brush::Solid(rgb_to_color(rgb, 0.95)), 2.0)
            .build(),
    );
}

/// Single-series live telemetry area chart colored dynamically by [`gradient_rgb`].
#[component]
pub(crate) fn AreaChart(
    /// Reactive snapshot signal supplying the metric history.
    snapshot: RwSignal<Arc<Snapshot>>,
    /// Which metric series to plot.
    metric: MetricKind,
    /// Optional fixed RGB color override; when `None`, uses [`gradient_rgb`] of the latest sample.
    #[prop(optional)]
    color: Option<(u8, u8, u8)>,
    /// CSS class controlling chart height and styling.
    #[prop(into, default = "chart-canvas".to_string())]
    class: String,
) -> impl IntoView {
    zgui::elements::canvas()
        .class(class)
        .draw(move |cx| {
            let width = f64::from(cx.size.width.0);
            let height = f64::from(cx.size.height.0);
            if width <= 2.0 || height <= 2.0 {
                return;
            }
            draw_grid(cx, width, height);

            let snap = snapshot.get();
            let series = snap.history.series(metric);
            let latest = series.iter().rev().flatten().copied().next().unwrap_or(0.0);
            let rgb = color.unwrap_or_else(|| gradient_rgb(latest));
            draw_series(cx, &series, width, height, rgb, 0.36);
        })
        .into_view()
}

/// Dual-series live telemetry area chart (e.g. RAM + Swap, Network RX + TX, Disk Read + Write).
#[component]
pub(crate) fn DualAreaChart(
    /// Reactive snapshot signal supplying the metric history.
    snapshot: RwSignal<Arc<Snapshot>>,
    /// Primary metric series.
    primary: MetricKind,
    /// Secondary metric series.
    secondary: MetricKind,
    /// RGB color for the primary series.
    primary_color: (u8, u8, u8),
    /// RGB color for the secondary series.
    secondary_color: (u8, u8, u8),
    /// CSS class controlling chart height and styling.
    #[prop(into, default = "chart-canvas".to_string())]
    class: String,
) -> impl IntoView {
    zgui::elements::canvas()
        .class(class)
        .draw(move |cx| {
            let width = f64::from(cx.size.width.0);
            let height = f64::from(cx.size.height.0);
            if width <= 2.0 || height <= 2.0 {
                return;
            }
            draw_grid(cx, width, height);

            let snap = snapshot.get();
            let primary_series = snap.history.series(primary);
            let secondary_series = snap.history.series(secondary);
            draw_series(cx, &secondary_series, width, height, secondary_color, 0.22);
            draw_series(cx, &primary_series, width, height, primary_color, 0.32);
        })
        .into_view()
}

/// Hardware-accelerated rounded horizontal meter bar colored along the `toptop` gradient.
#[component]
pub(crate) fn UsageBar(
    /// Reactive percentage signal in `0.0..=100.0`.
    pct: Signal<f64>,
    /// Optional fixed RGB color override; defaults to [`gradient_rgb`].
    #[prop(optional)]
    color: Option<(u8, u8, u8)>,
    /// CSS class controlling height and width.
    #[prop(into, default = "usage-bar".to_string())]
    class: String,
) -> impl IntoView {
    zgui::elements::canvas()
        .class(class)
        .draw(move |cx| {
            let width = f64::from(cx.size.width.0);
            let height = f64::from(cx.size.height.0);
            if width <= 1.0 || height <= 1.0 {
                return;
            }
            let radius = (height / 2.0).min(6.0);
            let track = kurbo::RoundedRect::new(0.0, 0.0, width, height, radius).to_path(0.1);
            cx.scene.push(
                ShapeBuilder::new(track)
                    .fill(Brush::Solid(Color::srgb(0.14, 0.18, 0.26, 1.0)))
                    .build(),
            );

            let value = pct.get().clamp(0.0, 100.0);
            let fill_w = (width * (value / 100.0)).clamp(0.0, width);
            if fill_w > 0.5 {
                let rgb = color.unwrap_or_else(|| gradient_rgb(value));
                let fill = kurbo::RoundedRect::new(0.0, 0.0, fill_w, height, radius).to_path(0.1);
                cx.scene.push(
                    ShapeBuilder::new(fill)
                        .fill(Brush::Solid(rgb_to_color(rgb, 0.95)))
                        .build(),
                );
            }
        })
        .into_view()
}
