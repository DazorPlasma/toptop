//! General system overview dashboard tab.

use zgui::prelude::*;

#[allow(unused_imports)]
use crate::gui::charts::{
    AreaChart, AreaChartProps, DualAreaChart, DualAreaChartProps, UsageBar, UsageBarProps,
};
use crate::{
    gui::state::GuiState,
    snapshot::MetricKind,
    utils::{format_bytes_dyn, format_freq, format_percent, format_uptime},
};

/// Renders the General overview dashboard with live KPI cards, sparklines, and host metadata.
#[component]
pub(crate) fn GeneralTab(
    /// Shared reactive GUI state.
    state: GuiState,
) -> impl IntoView {
    let snap = state.snapshot;
    let cpu_model = state.cpu_model;

    let cpu_pct = Signal::derive(move || snap.get().global_usage);
    let mem_pct = Signal::derive(move || snap.get().mem_used_pct());
    let gpu_pct = Signal::derive(move || {
        let s = snap.get();
        if s.gpu_metrics.utilization_available {
            s.gpu_metrics.utilization_pct
        } else {
            0.0
        }
    });
    let bat_pct = Signal::derive(move || {
        snap.get()
            .battery
            .as_ref()
            .map(|b| f64::from(b.capacity_pct))
            .unwrap_or(0.0)
    });
    let root_disk_pct = Signal::derive(move || {
        let s = snap.get();
        s.disk_mounts
            .iter()
            .find(|m| m.mount_point == "/")
            .or_else(|| s.disk_mounts.first())
            .map(|m| m.used_pct)
            .unwrap_or(0.0)
    });

    view! {
        column(class = "page") {
            // Top KPI cards row
            box(class = "grid-5") {
                // CPU KPI
                column(class = "panel") {
                    row(class = "panel__header") {
                        text(class = "panel__title") {"CPU"}
                        text(class = "panel__subtitle") {
                            {move || {
                                let s = snap.get();
                                if s.cpu_temp > 0 {
                                    format!("{}°C", s.cpu_temp)
                                } else {
                                    format!("{} cores", s.core_usages.len())
                                }
                            }}
                        }
                    }
                    text(class = "kpi-value") {{move || format_percent(snap.get().global_usage)}}
                    UsageBar(pct = cpu_pct, class = "usage-bar--sm")
                    AreaChart(snapshot = snap, metric = MetricKind::Cpu, class = "chart-canvas--sm")
                    text(class = "kpi-meta") {
                        {move || {
                            let s = snap.get();
                            format!(
                                "{} · {} cores",
                                format_freq(s.cpu_cur_mhz),
                                s.core_usages.len()
                            )
                        }}
                    }
                }

                // Memory KPI
                column(class = "panel") {
                    row(class = "panel__header") {
                        text(class = "panel__title") {"Memory"}
                        text(class = "panel__subtitle") {
                            {move || {
                                let s = snap.get();
                                format!("Swap {}", format_percent(s.swap_used_pct()))
                            }}
                        }
                    }
                    text(class = "kpi-value") {{move || format_percent(snap.get().mem_used_pct())}}
                    UsageBar(pct = mem_pct, class = "usage-bar--sm")
                    DualAreaChart(
                        snapshot = snap,
                        primary = MetricKind::Mem,
                        secondary = MetricKind::Swap,
                        primary_color = (56, 189, 248),
                        secondary_color = (167, 139, 250),
                        class = "chart-canvas--sm",
                    )
                    text(class = "kpi-meta") {
                        {move || {
                            let m = snap.get().mem;
                            format!(
                                "{:.1} / {:.1} GiB",
                                m.used_mem_mb as f64 / 1024.0,
                                m.total_mem_mb as f64 / 1024.0
                            )
                        }}
                    }
                }

                // GPU KPI
                column(class = "panel") {
                    row(class = "panel__header") {
                        text(class = "panel__title") {"GPU"}
                        text(class = "panel__subtitle") {
                            {move || {
                                let g = &snap.get().gpu_metrics;
                                if g.temp_c > 0 {
                                    format!("{}°C", g.temp_c)
                                } else {
                                    g.driver.clone()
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
                    UsageBar(pct = gpu_pct, class = "usage-bar--sm")
                    AreaChart(snapshot = snap, metric = MetricKind::Gpu, class = "chart-canvas--sm")
                    text(class = "kpi-meta") {
                        {move || {
                            let g = &snap.get().gpu_metrics;
                            if g.vram_total_mb > 0 {
                                format!(
                                    "VRAM {:.1} / {:.1} GiB",
                                    g.vram_used_mb as f64 / 1024.0,
                                    g.vram_total_mb as f64 / 1024.0
                                )
                            } else {
                                g.name.clone()
                            }
                        }}
                    }
                }

                // Network KPI
                column(class = "panel") {
                    row(class = "panel__header") {
                        text(class = "panel__title") {"Network"}
                        text(class = "panel__subtitle") {
                            {move || {
                                let info = &snap.get().sys_info;
                                if info.net_interface.is_empty() {
                                    "Offline".to_string()
                                } else {
                                    info.net_interface.clone()
                                }
                            }}
                        }
                    }
                    text(class = "kpi-value") {
                        {move || {
                            let s = snap.get();
                            let rx: f64 = s.net_ifaces.iter().map(|i| i.rx_speed).sum();
                            format!("{}/s", format_bytes_dyn(rx))
                        }}
                    }
                    DualAreaChart(
                        snapshot = snap,
                        primary = MetricKind::NetRx,
                        secondary = MetricKind::NetTx,
                        primary_color = (52, 211, 153),
                        secondary_color = (251, 191, 36),
                        class = "chart-canvas--sm",
                    )
                    text(class = "kpi-meta") {
                        {move || {
                            let s = snap.get();
                            let tx: f64 = s.net_ifaces.iter().map(|i| i.tx_speed).sum();
                            let conns = s.net_connections.as_ref().map(Vec::len).unwrap_or(0);
                            format!("TX {}/s · {} conns", format_bytes_dyn(tx), conns)
                        }}
                    }
                }

                // Disk KPI
                column(class = "panel") {
                    row(class = "panel__header") {
                        text(class = "panel__title") {"Disk"}
                        text(class = "panel__subtitle") {
                            {move || {
                                let s = snap.get();
                                let mount = s
                                    .disk_mounts
                                    .iter()
                                    .find(|m| m.mount_point == "/")
                                    .or_else(|| s.disk_mounts.first());
                                mount
                                    .map(|m| format!("{} {}", m.mount_point, format_percent(m.used_pct)))
                                    .unwrap_or_else(|| format!("{} disks", s.disk_io.disks.len()))
                            }}
                        }
                    }
                    text(class = "kpi-value") {
                        {move || {
                            let d = &snap.get().disk_io;
                            format!("{}/s", format_bytes_dyn(d.read_speed + d.write_speed))
                        }}
                    }
                    UsageBar(pct = root_disk_pct, class = "usage-bar--sm")
                    DualAreaChart(
                        snapshot = snap,
                        primary = MetricKind::DiskRead,
                        secondary = MetricKind::DiskWrite,
                        primary_color = (56, 189, 248),
                        secondary_color = (251, 113, 133),
                        class = "chart-canvas--sm",
                    )
                    text(class = "kpi-meta") {
                        {move || {
                            let d = &snap.get().disk_io;
                            format!(
                                "R {}/s · W {}/s",
                                format_bytes_dyn(d.read_speed),
                                format_bytes_dyn(d.write_speed)
                            )
                        }}
                    }
                }
            }

            // System Overview & Hardware Details
            box(class = "grid-2") {
                column(class = "panel") {
                    row(class = "panel__header") {
                        text(class = "panel__title") {"System Identity"}
                        control(
                            class = "icon-btn icon-btn--primary",
                            tabindex = Focus::Sequential,
                            on:click = move |_| state.copy_overview(),
                        ) {
                            {move || if state.copied_feedback.get() { "Copied!" } else { "Copy Overview" }}
                        }
                    }
                    column(class = "kv-list") {
                        row(class = "kv-row") {
                            text(class = "kv-key") {"Host"}
                            text(class = "kv-val") {{move || snap.get().sys_info.hostname.clone()}}
                        }
                        row(class = "kv-row") {
                            text(class = "kv-key") {"OS"}
                            text(class = "kv-val") {{move || snap.get().sys_info.os_name.clone()}}
                        }
                        row(class = "kv-row") {
                            text(class = "kv-key") {"Kernel"}
                            text(class = "kv-val") {{move || snap.get().sys_info.kernel.clone()}}
                        }
                        row(class = "kv-row") {
                            text(class = "kv-key") {"Uptime"}
                            text(class = "kv-val") {{move || format_uptime(snap.get().sys_info.uptime_secs)}}
                        }
                        row(class = "kv-row") {
                            text(class = "kv-key") {"Desktop"}
                            text(class = "kv-val") {{move || snap.get().sys_info.desktop.clone()}}
                        }
                        row(class = "kv-row") {
                            text(class = "kv-key") {"Shell"}
                            text(class = "kv-val") {{move || snap.get().sys_info.shell.clone()}}
                        }
                        row(class = "kv-row") {
                            text(class = "kv-key") {"Local IP"}
                            text(class = "kv-val") {
                                {move || {
                                    let info = &snap.get().sys_info;
                                    if info.net_interface.is_empty() {
                                        info.local_ip.clone()
                                    } else {
                                        format!("{} ({})", info.local_ip, info.net_interface)
                                    }
                                }}
                            }
                        }
                        row(class = "kv-row") {
                            text(class = "kv-key") {"Locale"}
                            text(class = "kv-val") {{move || snap.get().sys_info.locale.clone()}}
                        }
                    }
                }

                column(class = "panel") {
                    row(class = "panel__header") {
                        text(class = "panel__title") {"Hardware & Power"}
                        text(class = "panel__subtitle") {
                            {move || format!("{} displays", snap.get().sys_info.displays.len())}
                        }
                    }
                    column(class = "kv-list") {
                        row(class = "kv-row") {
                            text(class = "kv-key") {"CPU Model"}
                            text(class = "kv-val") {{move || cpu_model.get()}}
                        }
                        row(class = "kv-row") {
                            text(class = "kv-key") {"Memory"}
                            text(class = "kv-val") {{move || snap.get().ram_info.clone()}}
                        }
                        row(class = "kv-row") {
                            text(class = "kv-key") {"GPU"}
                            text(class = "kv-val") {
                                {move || {
                                    let g = &snap.get().gpu_metrics;
                                    if g.name.is_empty() {
                                        "Not detected".to_string()
                                    } else {
                                        g.name.clone()
                                    }
                                }}
                            }
                        }
                        row(class = "kv-row") {
                            text(class = "kv-key") {"GPU Driver"}
                            text(class = "kv-val") {
                                {move || {
                                    let g = &snap.get().gpu_metrics;
                                    if g.gl_mesa_version.is_empty() {
                                        g.driver.clone()
                                    } else {
                                        format!("{} · Mesa {}", g.driver, g.gl_mesa_version)
                                    }
                                }}
                            }
                        }
                        row(class = "kv-row") {
                            text(class = "kv-key") {"Displays"}
                            text(class = "kv-val") {
                                {move || {
                                    let displays = &snap.get().sys_info.displays;
                                    if displays.is_empty() {
                                        "None detected".to_string()
                                    } else {
                                        displays
                                            .iter()
                                            .map(|d| format!("{} ({})", d.name, d.resolution))
                                            .collect::<Vec<_>>()
                                            .join(", ")
                                    }
                                }}
                            }
                        }
                    }

                    if move || snap.get().battery.is_some() {
                        column(class = "kv-list") {
                            row(class = "panel__header") {
                                text(class = "panel__title") {"Battery"}
                                text(class = "panel__subtitle") {
                                    {move || {
                                        snap.get()
                                            .battery
                                            .as_ref()
                                            .map(|b| format!("{} · {}%", b.status, b.capacity_pct))
                                            .unwrap_or_default()
                                    }}
                                }
                            }
                            UsageBar(pct = bat_pct, class = "usage-bar--sm")
                            text(class = "kpi-meta") {
                                {move || {
                                    snap.get()
                                        .battery
                                        .as_ref()
                                        .map(|b| {
                                            let power = b
                                                .power_w
                                                .map(|w| format!("{w:.1} W"))
                                                .unwrap_or_else(|| "N/A".to_string());
                                            let plan = b
                                                .power_plan
                                                .as_deref()
                                                .unwrap_or("Default");
                                            format!(
                                                "{} · Power {} · Profile {} · Health {}",
                                                b.name, power, plan, b.health
                                            )
                                        })
                                        .unwrap_or_default()
                                }}
                            }
                        }
                    }
                }
            }
        }
    }
}
