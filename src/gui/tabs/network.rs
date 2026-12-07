//! Network interfaces, live RX/TX throughput chart, and active socket connections tab.

use zgui::prelude::*;

#[allow(unused_imports)]
use crate::gui::charts::{DualAreaChart, DualAreaChartProps};
use crate::{
    gui::state::GuiState,
    snapshot::MetricKind,
    system::NetConnectionInfo,
    utils::format_bytes_dyn,
};

/// Maximum number of socket connections rendered at once to keep frame times fast.
const MAX_CONN_ROWS: usize = 120;

/// Renders the Network tab with live throughput charts, interface cards, and active connections.
#[component]
pub(crate) fn NetworkTab(
    /// Shared reactive GUI state.
    state: GuiState,
) -> impl IntoView {
    let snap = state.snapshot;

    view! {
        column(class = "page") {
            // Live RX / TX throughput chart
            column(class = "panel") {
                row(class = "panel__header") {
                    column {
                        text(class = "panel__title") {"Network Throughput"}
                        text(class = "panel__subtitle") {
                            {move || {
                                let info = &snap.get().sys_info;
                                format!("Local IP {} · Primary {}", info.local_ip, info.net_interface)
                            }}
                        }
                    }
                    row(class = "legend-row") {
                        row(class = "legend-item") {
                            box(class = "legend-dot dot-emerald") {}
                            text {
                                {move || {
                                    let rx: f64 = snap.get().net_ifaces.iter().map(|i| i.rx_speed).sum();
                                    format!("RX {}/s", format_bytes_dyn(rx))
                                }}
                            }
                        }
                        row(class = "legend-item") {
                            box(class = "legend-dot dot-amber") {}
                            text {
                                {move || {
                                    let tx: f64 = snap.get().net_ifaces.iter().map(|i| i.tx_speed).sum();
                                    format!("TX {}/s", format_bytes_dyn(tx))
                                }}
                            }
                        }
                    }
                }
                DualAreaChart(
                    snapshot = snap,
                    primary = MetricKind::NetRx,
                    secondary = MetricKind::NetTx,
                    primary_color = (52, 211, 153),
                    secondary_color = (251, 191, 36),
                    class = "chart-canvas--lg",
                )
            }

            // Network Interfaces grid
            box(class = "grid-2") {
                for iface_name in move || {
                    snap.get()
                        .net_ifaces
                        .iter()
                        .map(|i| i.name.clone())
                        .collect::<Vec<String>>()
                }, key = |name: &String| name.clone() {
                    InterfaceCard(snapshot = snap, name = iface_name)
                }
            }

            // Active socket connections table
            column(class = "table-wrap") {
                row(class = "table-head") {
                    text(class = "panel__title") {
                        {move || {
                            let count = snap
                                .get()
                                .net_connections
                                .as_ref()
                                .map(Vec::len)
                                .unwrap_or(0);
                            format!("Active Connections ({count})")
                        }}
                    }
                }

                row(class = "table-head") {
                    text(class = "col-state") {"PROTO"}
                    text(class = "col-name") {"LOCAL"}
                    text(class = "col-name") {"REMOTE"}
                    text(class = "col-io") {"STATE"}
                    text(class = "col-user") {"PROCESS"}
                }

                if move || snap.get().net_connections.is_err() {
                    column(class = "empty-state") {
                        text {
                            {move || {
                                snap.get()
                                    .net_connections
                                    .as_ref()
                                    .err()
                                    .copied()
                                    .unwrap_or("Unable to read network connections")
                            }}
                        }
                    }
                } else {
                    column(class = "table-body") {
                        for item in move || {
                            snap.get()
                                .net_connections
                                .as_ref()
                                .map(|list| {
                                    list.iter()
                                        .take(MAX_CONN_ROWS)
                                        .cloned()
                                        .enumerate()
                                        .collect::<Vec<_>>()
                                })
                                .unwrap_or_default()
                        }, key = |(idx, c): &(usize, NetConnectionInfo)| {
                            format!("{idx}-{}-{}-{}", c.proto, c.local_port, c.remote_port)
                        } {
                            ConnectionRow(conn = item.1)
                        }
                    }
                }
            }
        }
    }
}

/// Card displaying a single network interface's live state, link speed, and throughput.
#[component]
fn InterfaceCard(
    /// Reactive snapshot signal.
    snapshot: RwSignal<std::sync::Arc<crate::snapshot::Snapshot>>,
    /// Network interface name (e.g. `enp34s0`).
    name: String,
) -> impl IntoView {
    let iface_name = name.clone();
    let iface_sig = Signal::derive_local(move || {
        snapshot
            .get()
            .net_ifaces
            .iter()
            .find(|i| i.name == iface_name)
            .cloned()
    });

    view! {
        column(class = "panel") {
            row(class = "panel__header") {
                row(class = "legend-row") {
                    text(class = "panel__title") {{name.clone()}}
                    text(
                        class = "badge-down",
                        class:badge-up = move || iface_sig.get().is_some_and(|i| i.operstate == "up"),
                    ) {
                        {move || iface_sig.get().map(|i| i.operstate.to_uppercase()).unwrap_or_default()}
                    }
                }
                text(class = "panel__subtitle") {
                    {move || {
                        iface_sig
                            .get()
                            .map(|i| {
                                if i.speed_mbps > 0 {
                                    format!("{} Mbps · {}", i.speed_mbps, i.duplex)
                                } else {
                                    i.duplex
                                }
                            })
                            .unwrap_or_default()
                    }}
                }
            }
            column(class = "kv-list") {
                row(class = "kv-row") {
                    text(class = "kv-key") {"MAC"}
                    text(class = "kv-val") {
                        {move || {
                            iface_sig
                                .get()
                                .map(|i| if i.mac.is_empty() { "N/A".to_string() } else { i.mac })
                                .unwrap_or_else(|| "N/A".to_string())
                        }}
                    }
                }
                row(class = "kv-row") {
                    text(class = "kv-key") {"Download (RX)"}
                    text(class = "kv-val") {
                        {move || {
                            iface_sig
                                .get()
                                .map(|i| format!(
                                    "{}/s  (Total {})",
                                    format_bytes_dyn(i.rx_speed),
                                    format_bytes_dyn(i.rx_bytes as f64)
                                ))
                                .unwrap_or_default()
                        }}
                    }
                }
                row(class = "kv-row") {
                    text(class = "kv-key") {"Upload (TX)"}
                    text(class = "kv-val") {
                        {move || {
                            iface_sig
                                .get()
                                .map(|i| format!(
                                    "{}/s  (Total {})",
                                    format_bytes_dyn(i.tx_speed),
                                    format_bytes_dyn(i.tx_bytes as f64)
                                ))
                                .unwrap_or_default()
                        }}
                    }
                }
            }
        }
    }
}

/// Row displaying one active network socket connection.
#[component]
fn ConnectionRow(
    /// Connection details.
    conn: NetConnectionInfo,
) -> impl IntoView {
    let local = match &conn.local_host {
        Some(h) if !h.is_empty() => format!("{h}:{}", conn.local_port),
        _ => format!("{}:{}", conn.local_ip, conn.local_port),
    };
    let remote = match &conn.remote_host {
        Some(h) if !h.is_empty() => format!("{h}:{}", conn.remote_port),
        _ => format!("{}:{}", conn.remote_ip, conn.remote_port),
    };
    let owner = match (&conn.process_name, conn.pid) {
        (Some(name), Some(pid)) => format!("{name} ({pid})"),
        (Some(name), None) => name.clone(),
        (None, Some(pid)) => format!("pid {pid}"),
        (None, None) => "-".to_string(),
    };

    view! {
        row(class = "table-row") {
            text(class = "col-state") {{conn.proto}}
            text(class = "col-name") {{local}}
            text(class = "col-name") {{remote}}
            text(class = "col-io") {{conn.state}}
            text(class = "col-user") {{owner}}
        }
    }
}
