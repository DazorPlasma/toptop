//! CPU and RAM telemetry tab with live charts and per-core utilization breakdown.

use zgui::prelude::*;

#[allow(unused_imports)]
use crate::gui::charts::{
    AreaChart, AreaChartProps, DualAreaChart, DualAreaChartProps, UsageBar, UsageBarProps,
};
use crate::{
    gui::state::GuiState,
    snapshot::MetricKind,
    utils::{format_freq, format_percent},
};

/// Renders the CPU / RAM tab with live history charts, frequencies, thermals, and per-core bars.
#[component]
pub(crate) fn CpuRamTab(
    /// Shared reactive GUI state.
    state: GuiState,
) -> impl IntoView {
    let snap = state.snapshot;
    let cpu_model = state.cpu_model;

    let mem_pct = Signal::derive(move || snap.get().mem_used_pct());
    let swap_pct = Signal::derive(move || snap.get().swap_used_pct());
    let core_indices = Memo::new(move |_| {
        let count = snap.get().core_usages.len();
        (0..count).collect::<Vec<usize>>()
    });

    view! {
        column(class = "page") {
            box(class = "grid-2") {
                // CPU History Card
                column(class = "panel") {
                    row(class = "panel__header") {
                        column {
                            text(class = "panel__title") {"CPU Utilization"}
                            text(class = "panel__subtitle") {{move || cpu_model.get()}}
                        }
                        text(class = "kpi-value") {{move || format_percent(snap.get().global_usage)}}
                    }
                    AreaChart(snapshot = snap, metric = MetricKind::Cpu, class = "chart-canvas--lg")
                    box(class = "grid-3") {
                        column(class = "core-cell") {
                            text(class = "core-cell__id") {"Current Clock"}
                            text(class = "core-cell__pct") {{move || format_freq(snap.get().cpu_cur_mhz)}}
                        }
                        column(class = "core-cell") {
                            text(class = "core-cell__id") {"Range"}
                            text(class = "core-cell__pct") {
                                {move || {
                                    let s = snap.get();
                                    format!(
                                        "{} – {}",
                                        format_freq(s.cpu_min_mhz),
                                        format_freq(s.cpu_max_mhz)
                                    )
                                }}
                            }
                        }
                        column(class = "core-cell") {
                            text(class = "core-cell__id") {"Package Temp"}
                            text(class = "core-cell__pct") {
                                {move || {
                                    let t = snap.get().cpu_temp;
                                    if t > 0 { format!("{t}°C") } else { "N/A".to_string() }
                                }}
                            }
                        }
                    }
                }

                // Memory & Swap History Card
                column(class = "panel") {
                    row(class = "panel__header") {
                        column {
                            text(class = "panel__title") {"Memory & Swap"}
                            text(class = "panel__subtitle") {{move || snap.get().ram_info.clone()}}
                        }
                        text(class = "kpi-value") {{move || format_percent(snap.get().mem_used_pct())}}
                    }
                    DualAreaChart(
                        snapshot = snap,
                        primary = MetricKind::Mem,
                        secondary = MetricKind::Swap,
                        primary_color = (56, 189, 248),
                        secondary_color = (167, 139, 250),
                        class = "chart-canvas--lg",
                    )
                    row(class = "legend-row") {
                        row(class = "legend-item") {
                            box(class = "legend-dot dot-cyan") {}
                            text {
                                {move || {
                                    let m = snap.get().mem;
                                    format!(
                                        "RAM {:.2} / {:.2} GiB (Cached {:.2} GiB)",
                                        m.used_mem_mb as f64 / 1024.0,
                                        m.total_mem_mb as f64 / 1024.0,
                                        m.cached_mem_mb as f64 / 1024.0
                                    )
                                }}
                            }
                        }
                        row(class = "legend-item") {
                            box(class = "legend-dot dot-violet") {}
                            text {
                                {move || {
                                    let m = snap.get().mem;
                                    format!(
                                        "Swap {:.2} / {:.2} GiB",
                                        m.used_swap_mb as f64 / 1024.0,
                                        m.total_swap_mb as f64 / 1024.0
                                    )
                                }}
                            }
                        }
                    }
                    column(class = "kv-list") {
                        row(class = "kv-row") {
                            text(class = "kv-key") {"Physical RAM"}
                            text(class = "kv-val") {{move || format_percent(snap.get().mem_used_pct())}}
                        }
                        UsageBar(pct = mem_pct, class = "usage-bar--sm")
                        row(class = "kv-row") {
                            text(class = "kv-key") {"Swap Space"}
                            text(class = "kv-val") {{move || format_percent(snap.get().swap_used_pct())}}
                        }
                        UsageBar(pct = swap_pct, color = (167, 139, 250), class = "usage-bar--sm")
                        if move || snap.get().ram_temp.is_some() {
                            row(class = "kv-row") {
                                text(class = "kv-key") {"DIMM Temperature"}
                                text(class = "kv-val") {
                                    {move || snap.get().ram_temp.map(|t| format!("{t}°C")).unwrap_or_default()}
                                }
                            }
                        }
                    }
                }
            }

            // Per-Core Utilization Grid
            column(class = "panel") {
                row(class = "panel__header") {
                    text(class = "panel__title") {"Per-Core Utilization"}
                    text(class = "panel__subtitle") {
                        {move || format!("{} logical CPUs", snap.get().core_usages.len())}
                    }
                }
                box(class = "cores-grid") {
                    for core_idx in move || core_indices.get(), key = |idx: &usize| *idx {
                        CoreCell(snapshot = snap, index = core_idx)
                    }
                }
            }
        }
    }
}

/// Single logical CPU core utilization tile with live percentage and gradient bar.
#[component]
fn CoreCell(
    /// Reactive snapshot signal.
    snapshot: RwSignal<std::sync::Arc<crate::snapshot::Snapshot>>,
    /// Zero-based logical core index.
    index: usize,
) -> impl IntoView {
    let pct = Signal::derive(move || {
        snapshot
            .get()
            .core_usages
            .get(index)
            .copied()
            .unwrap_or(0.0)
    });

    view! {
        column(class = "core-cell") {
            row(class = "core-cell__top") {
                text(class = "core-cell__id") {{format!("CPU {index:02}")}}
                text(class = "core-cell__pct") {{move || format_percent(pct.get())}}
            }
            UsageBar(pct = pct, class = "usage-bar--sm")
        }
    }
}
