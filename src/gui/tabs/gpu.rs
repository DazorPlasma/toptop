//! GPU telemetry tab: utilization & VRAM charts, clocks, thermals, power, fans, and OpenGL stack.

use zgui::prelude::*;

#[allow(unused_imports)]
use crate::gui::charts::{AreaChart, AreaChartProps, UsageBar, UsageBarProps};
use crate::{
    gui::state::GuiState,
    snapshot::MetricKind,
    utils::{format_freq, format_percent},
};

/// Renders the GPU telemetry dashboard tab.
#[component]
pub(crate) fn GpuTab(
    /// Shared reactive GUI state.
    state: GuiState,
) -> impl IntoView {
    let snap = state.snapshot;
    let util_pct = Signal::derive(move || {
        let g = &snap.get().gpu_metrics;
        if g.utilization_available {
            g.utilization_pct
        } else {
            0.0
        }
    });
    let vram_pct = Signal::derive(move || snap.get().vram_used_pct());
    let gtt_pct = Signal::derive(move || {
        let g = &snap.get().gpu_metrics;
        if g.gtt_total_mb > 0 {
            (g.gtt_used_mb as f64 / g.gtt_total_mb as f64) * 100.0
        } else {
            0.0
        }
    });

    view! {
        column(class = "page") {
            // Live GPU & VRAM Charts
            box(class = "grid-2") {
                column(class = "panel") {
                    row(class = "panel__header") {
                        column {
                            text(class = "panel__title") {"GPU Core Utilization"}
                            text(class = "panel__subtitle") {
                                {move || {
                                    let g = &snap.get().gpu_metrics;
                                    if g.name.is_empty() {
                                        "No GPU detected".to_string()
                                    } else {
                                        g.name.clone()
                                    }
                                }}
                            }
                        }
                        text(class = "kpi-value") {
                            {move || {
                                let g = &snap.get().gpu_metrics;
                                if g.utilization_available {
                                    format_percent(g.utilization_pct)
                                } else {
                                    "N/A".to_string()
                                }
                            }}
                        }
                    }
                    UsageBar(pct = util_pct, class = "usage-bar--sm")
                    AreaChart(snapshot = snap, metric = MetricKind::Gpu, class = "chart-canvas--lg")
                }

                column(class = "panel") {
                    row(class = "panel__header") {
                        column {
                            text(class = "panel__title") {"Dedicated VRAM"}
                            text(class = "panel__subtitle") {
                                {move || {
                                    let g = &snap.get().gpu_metrics;
                                    if g.vram_total_mb > 0 {
                                        format!(
                                            "{:.2} / {:.2} GiB",
                                            g.vram_used_mb as f64 / 1024.0,
                                            g.vram_total_mb as f64 / 1024.0
                                        )
                                    } else {
                                        "Unavailable".to_string()
                                    }
                                }}
                            }
                        }
                        text(class = "kpi-value") {{move || format_percent(snap.get().vram_used_pct())}}
                    }
                    UsageBar(pct = vram_pct, color = (56, 189, 248), class = "usage-bar--sm")
                    AreaChart(
                        snapshot = snap,
                        metric = MetricKind::GpuVram,
                        color = (56, 189, 248),
                        class = "chart-canvas--lg",
                    )
                }
            }

            // Clocks, Power, Thermals & Driver Stack
            box(class = "grid-2") {
                column(class = "panel") {
                    row(class = "panel__header") {
                        text(class = "panel__title") {"Clocks, Power & Thermals"}
                        text(class = "panel__subtitle") {
                            {move || {
                                let g = &snap.get().gpu_metrics;
                                if g.pcie_link.is_empty() {
                                    g.driver.clone()
                                } else {
                                    g.pcie_link.clone()
                                }
                            }}
                        }
                    }
                    column(class = "kv-list") {
                        row(class = "kv-row") {
                            text(class = "kv-key") {"Core Clock"}
                            text(class = "kv-val") {
                                {move || {
                                    let g = &snap.get().gpu_metrics;
                                    if g.cur_mhz > 0.0 {
                                        format!(
                                            "{} (range {} – {})",
                                            format_freq(g.cur_mhz),
                                            format_freq(g.min_mhz),
                                            format_freq(g.max_mhz)
                                        )
                                    } else {
                                        "N/A".to_string()
                                    }
                                }}
                            }
                        }
                        row(class = "kv-row") {
                            text(class = "kv-key") {"Memory Clock"}
                            text(class = "kv-val") {
                                {move || {
                                    let m = snap.get().gpu_metrics.mem_cur_mhz;
                                    if m > 0.0 { format_freq(m) } else { "N/A".to_string() }
                                }}
                            }
                        }
                        row(class = "kv-row") {
                            text(class = "kv-key") {"Power Draw"}
                            text(class = "kv-val") {
                                {move || {
                                    let g = &snap.get().gpu_metrics;
                                    if g.power_w > 0.0 {
                                        if g.power_cap_w > 0.0 {
                                            format!("{:.1} W / {:.1} W", g.power_w, g.power_cap_w)
                                        } else {
                                            format!("{:.1} W", g.power_w)
                                        }
                                    } else {
                                        "N/A".to_string()
                                    }
                                }}
                            }
                        }
                        row(class = "kv-row") {
                            text(class = "kv-key") {"Voltage"}
                            text(class = "kv-val") {
                                {move || {
                                    let v = snap.get().gpu_metrics.voltage_mv;
                                    if v > 0 { format!("{v} mV") } else { "N/A".to_string() }
                                }}
                            }
                        }
                        row(class = "kv-row") {
                            text(class = "kv-key") {"Temperatures"}
                            text(class = "kv-val") {
                                {move || {
                                    let g = &snap.get().gpu_metrics;
                                    let mut parts = Vec::new();
                                    if g.temp_edge_c > 0 {
                                        parts.push(format!("Edge {}°C", g.temp_edge_c));
                                    }
                                    if g.temp_junction_c > 0 {
                                        parts.push(format!("Junction {}°C", g.temp_junction_c));
                                    }
                                    if g.temp_mem_c > 0 {
                                        parts.push(format!("Mem {}°C", g.temp_mem_c));
                                    }
                                    if parts.is_empty() {
                                        if g.temp_c > 0 {
                                            format!("{}°C", g.temp_c)
                                        } else {
                                            "N/A".to_string()
                                        }
                                    } else {
                                        parts.join(" · ")
                                    }
                                }}
                            }
                        }
                        row(class = "kv-row") {
                            text(class = "kv-key") {"Fan"}
                            text(class = "kv-val") {
                                {move || {
                                    let g = &snap.get().gpu_metrics;
                                    if g.fan_rpm > 0 || g.fan_pct > 0 {
                                        if g.fan_max_rpm > 0 {
                                            format!("{} / {} RPM ({}%)", g.fan_rpm, g.fan_max_rpm, g.fan_pct)
                                        } else {
                                            format!("{} RPM ({}%)", g.fan_rpm, g.fan_pct)
                                        }
                                    } else {
                                        "N/A / 0 RPM".to_string()
                                    }
                                }}
                            }
                        }
                        row(class = "kv-row") {
                            text(class = "kv-key") {"Shared GTT"}
                            text(class = "kv-val") {
                                {move || {
                                    let g = &snap.get().gpu_metrics;
                                    if g.gtt_total_mb > 0 {
                                        format!(
                                            "{:.2} / {:.2} GiB",
                                            g.gtt_used_mb as f64 / 1024.0,
                                            g.gtt_total_mb as f64 / 1024.0
                                        )
                                    } else {
                                        "N/A".to_string()
                                    }
                                }}
                            }
                        }
                        UsageBar(pct = gtt_pct, color = (167, 139, 250), class = "usage-bar--sm")
                    }
                }

                column(class = "panel") {
                    row(class = "panel__header") {
                        text(class = "panel__title") {"Driver & Graphics Stack"}
                        text(class = "panel__subtitle") {
                            {move || {
                                if snap.get().gpu_metrics.direct_rendering {
                                    "Direct Rendering: Yes"
                                } else {
                                    "Direct Rendering: Unknown"
                                }
                            }}
                        }
                    }
                    column(class = "kv-list") {
                        row(class = "kv-row") {
                            text(class = "kv-key") {"Kernel Driver"}
                            text(class = "kv-val") {{move || non_empty(&snap.get().gpu_metrics.driver)}}
                        }
                        row(class = "kv-row") {
                            text(class = "kv-key") {"Memory Vendor"}
                            text(class = "kv-val") {{move || non_empty(&snap.get().gpu_metrics.memory_vendor)}}
                        }
                        row(class = "kv-row") {
                            text(class = "kv-key") {"Mesa Version"}
                            text(class = "kv-val") {{move || non_empty(&snap.get().gpu_metrics.gl_mesa_version)}}
                        }
                        row(class = "kv-row") {
                            text(class = "kv-key") {"OpenGL Core"}
                            text(class = "kv-val") {{move || non_empty(&snap.get().gpu_metrics.gl_core_version)}}
                        }
                        row(class = "kv-row") {
                            text(class = "kv-key") {"OpenGL Compat"}
                            text(class = "kv-val") {{move || non_empty(&snap.get().gpu_metrics.gl_version)}}
                        }
                        row(class = "kv-row") {
                            text(class = "kv-key") {"GLSL"}
                            text(class = "kv-val") {{move || non_empty(&snap.get().gpu_metrics.glsl_version)}}
                        }
                        row(class = "kv-row") {
                            text(class = "kv-key") {"Vendor"}
                            text(class = "kv-val") {{move || non_empty(&snap.get().gpu_metrics.gl_vendor)}}
                        }
                        row(class = "kv-row") {
                            text(class = "kv-key") {"Renderer"}
                            text(class = "kv-val") {{move || non_empty(&snap.get().gpu_metrics.gl_renderer)}}
                        }
                    }
                }
            }
        }
    }
}

/// Returns `value` if non-empty, otherwise `"N/A"`.
fn non_empty(value: &str) -> String {
    if value.trim().is_empty() {
        "N/A".to_string()
    } else {
        value.to_string()
    }
}
