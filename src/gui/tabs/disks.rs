//! Disks, block device I/O, mounted partitions, and interactive storage breakdown tab.

use zgui::prelude::*;

#[allow(unused_imports)]
use crate::gui::charts::{DualAreaChart, DualAreaChartProps, UsageBar, UsageBarProps};
use crate::{
    gui::state::{GuiCommand, GuiState},
    snapshot::MetricKind,
    system::{PackageStorageCategory, PackageStorageItem, is_item_visible},
    utils::{format_bytes_dyn, format_percent},
};

/// Renders the Disks & Storage tab.
#[component]
pub(crate) fn DisksTab(
    /// Shared reactive GUI state.
    state: GuiState,
) -> impl IntoView {
    let snap = state.snapshot;
    let categories = state.storage_categories;
    let sub_tab = state.disk_sub_tab;
    let show_hidden = state.disk_show_hidden;
    let is_scanning = state.is_dust_scanning;

    let collect_visible_items = move || {
        let cats = categories.get();
        let idx = sub_tab.get().min(cats.len().saturating_sub(1));
        let hidden = show_hidden.get();
        let Some(cat) = cats.get(idx) else {
            return Vec::new();
        };
        cat.items
            .iter()
            .filter(|item| cat.name != "All" || is_item_visible(item, hidden))
            .take(150)
            .cloned()
            .collect::<Vec<PackageStorageItem>>()
    };

    let active_cat_name = Memo::new(move |_| {
        let cats = categories.get();
        let idx = sub_tab.get().min(cats.len().saturating_sub(1));
        cats.get(idx).map(|c| c.name.clone()).unwrap_or_default()
    });

    view! {
        column(class = "page") {
            // Disk I/O Chart & Physical Devices
            box(class = "grid-2") {
                column(class = "panel") {
                    row(class = "panel__header") {
                        text(class = "panel__title") {"Disk I/O Throughput"}
                        row(class = "legend-row") {
                            row(class = "legend-item") {
                                box(class = "legend-dot dot-cyan") {}
                                text {
                                    {move || format!("R {}/s", format_bytes_dyn(snap.get().disk_io.read_speed))}
                                }
                            }
                            row(class = "legend-item") {
                                box(class = "legend-dot dot-rose") {}
                                text {
                                    {move || format!("W {}/s", format_bytes_dyn(snap.get().disk_io.write_speed))}
                                }
                            }
                        }
                    }
                    DualAreaChart(
                        snapshot = snap,
                        primary = MetricKind::DiskRead,
                        secondary = MetricKind::DiskWrite,
                        primary_color = (56, 189, 248),
                        secondary_color = (251, 113, 133),
                        class = "chart-canvas",
                    )
                    text(class = "kpi-meta") {
                        {move || {
                            let d = &snap.get().disk_io;
                            format!(
                                "Total Read {} · Total Written {}",
                                format_bytes_dyn(d.total_read_bytes as f64),
                                format_bytes_dyn(d.total_write_bytes as f64)
                            )
                        }}
                    }
                }

                column(class = "panel") {
                    row(class = "panel__header") {
                        text(class = "panel__title") {"Physical Block Devices"}
                        text(class = "panel__subtitle") {
                            {move || format!("{} devices", snap.get().disk_io.disks.len())}
                        }
                    }
                    column(class = "kv-list") {
                        for dev_name in move || {
                            snap.get()
                                .disk_io
                                .disks
                                .iter()
                                .map(|d| d.name.clone())
                                .collect::<Vec<String>>()
                        }, key = |name: &String| name.clone() {
                            DiskDeviceRow(snapshot = snap, name = dev_name)
                        }
                    }
                }
            }

            // Mounted Partitions
            column(class = "panel") {
                row(class = "panel__header") {
                    text(class = "panel__title") {"Mounted Filesystems"}
                    text(class = "panel__subtitle") {
                        {move || format!("{} mounts", snap.get().disk_mounts.len())}
                    }
                }
                box(class = "grid-2") {
                    for mount_key in move || {
                        snap.get()
                            .disk_mounts
                            .iter()
                            .map(|m| (m.device.clone(), m.mount_point.clone()))
                            .collect::<Vec<(String, String)>>()
                    }, key = |(dev, mp): &(String, String)| format!("{dev}:{mp}") {
                        MountCard(snapshot = snap, device = mount_key.0, mount_point = mount_key.1)
                    }
                }
            }

            // Package & Directory Storage Breakdown
            column(class = "panel") {
                row(class = "panel__header") {
                    text(class = "panel__title") {"Storage & Package Breakdown"}
                    row(class = "time-controls") {
                        control(
                            class = "icon-btn",
                            tabindex = Focus::Sequential,
                            on:click = move |_| show_hidden.update(|v| *v = !*v),
                        ) {
                            {move || if show_hidden.get() { "Hide Small/Dotfiles" } else { "Show All Files" }}
                        }
                        control(
                            class = "icon-btn icon-btn--primary",
                            tabindex = Focus::Sequential,
                            on:click = move |_| state.send(GuiCommand::ScanDustRoot),
                        ) {
                            {move || if is_scanning.get() { "Scanning with dust..." } else { "Scan Disk (dust)" }}
                        }
                    }
                }

                row(class = "subtabs") {
                    for entry in move || {
                        categories
                            .get()
                            .into_iter()
                            .enumerate()
                            .collect::<Vec<(usize, PackageStorageCategory)>>()
                    }, key = |(idx, c): &(usize, PackageStorageCategory)| format!("{idx}-{}", c.name) {
                        control(
                            class = "subtab",
                            class:active = move || sub_tab.get() == entry.0,
                            tabindex = Focus::Sequential,
                            on:click = move |_| sub_tab.set(entry.0),
                        ) {
                            {if entry.1.total_str.is_empty() {
                                entry.1.name.clone()
                            } else {
                                format!("{} ({})", entry.1.name, entry.1.total_str)
                            }}
                        }
                    }
                }

                column(class = "table-wrap") {
                    if move || collect_visible_items().is_empty() {
                        column(class = "empty-state") {
                            text {
                                {move || {
                                    if active_cat_name.get() == "All" {
                                        if is_scanning.get() {
                                            "Scanning filesystem with dust..."
                                        } else {
                                            "Click 'Scan Disk (dust)' to browse interactive directory sizes."
                                        }
                                    } else {
                                        "No items found in this storage category."
                                    }
                                }}
                            }
                        }
                    } else {
                        column(class = "table-body") {
                            for item in move || collect_visible_items(), key = |it: &PackageStorageItem| {
                                format!("{}-{}-{}-{}", it.depth, it.path, it.name, it.is_expanded)
                            } {
                                StorageItemRow(item = item, state = state)
                            }
                        }
                    }
                }
            }
        }
    }
}

/// Live row rendering one physical block device's model and R/W speeds.
#[component]
fn DiskDeviceRow(
    /// Reactive snapshot signal.
    snapshot: RwSignal<std::sync::Arc<crate::snapshot::Snapshot>>,
    /// Block device name (e.g. `nvme0n1`).
    name: String,
) -> impl IntoView {
    let dev_name = name.clone();
    let dev_sig = Signal::derive_local(move || {
        snapshot
            .get()
            .disk_io
            .disks
            .iter()
            .find(|d| d.name == dev_name)
            .cloned()
    });

    view! {
        row(class = "kv-row") {
            column {
                text(class = "kv-val") {{name.clone()}}
                text(class = "kv-key") {{move || dev_sig.get().map(|d| d.model).unwrap_or_default()}}
            }
            text(class = "kv-val") {
                {move || {
                    dev_sig
                        .get()
                        .map(|d| format!(
                            "R {}/s · W {}/s",
                            format_bytes_dyn(d.read_speed),
                            format_bytes_dyn(d.write_speed)
                        ))
                        .unwrap_or_default()
                }}
            }
        }
    }
}

/// Card rendering a single mounted filesystem partition and its live gradient usage bar.
#[component]
fn MountCard(
    /// Reactive snapshot signal.
    snapshot: RwSignal<std::sync::Arc<crate::snapshot::Snapshot>>,
    /// Block device path.
    device: String,
    /// Mount point path.
    mount_point: String,
) -> impl IntoView {
    let dev_key = device.clone();
    let mp_key = mount_point.clone();
    let mount_sig = Signal::derive_local(move || {
        snapshot
            .get()
            .disk_mounts
            .iter()
            .find(|m| m.device == dev_key && m.mount_point == mp_key)
            .cloned()
    });
    let dev_for_pct = device.clone();
    let mp_for_pct = mount_point.clone();
    let pct = Signal::derive(move || {
        snapshot
            .get()
            .disk_mounts
            .iter()
            .find(|m| m.device == dev_for_pct && m.mount_point == mp_for_pct)
            .map(|m| m.used_pct)
            .unwrap_or(0.0)
    });

    view! {
        column(class = "core-cell") {
            row(class = "core-cell__top") {
                text(class = "panel__title") {{mount_point.clone()}}
                text(class = "core-cell__pct") {{move || format_percent(pct.get())}}
            }
            UsageBar(pct = pct, class = "usage-bar--sm")
            row(class = "core-cell__top") {
                text(class = "core-cell__id") {
                    {move || {
                        let fs = mount_sig.get().map(|m| m.fs_type).unwrap_or_default();
                        format!("{device} ({fs})")
                    }}
                }
                text(class = "core-cell__id") {
                    {move || {
                        mount_sig
                            .get()
                            .map(|m| format!(
                                "{} / {} (Free {})",
                                format_bytes_dyn(m.used_bytes as f64),
                                format_bytes_dyn(m.total_bytes as f64),
                                format_bytes_dyn(m.free_bytes as f64)
                            ))
                            .unwrap_or_default()
                    }}
                }
            }
        }
    }
}

/// Interactive row inside the Storage & Package Breakdown tree.
#[component]
fn StorageItemRow(
    /// Storage entry metadata.
    item: PackageStorageItem,
    /// Shared GUI state for dispatching directory expand/collapse commands.
    state: GuiState,
) -> impl IntoView {
    let indent = "  ".repeat(item.depth);
    let marker = if item.is_scanning {
        "[...] "
    } else if item.is_dir {
        if item.is_expanded { "v " } else { "> " }
    } else {
        "  "
    };
    let display_name = format!("{indent}{marker}{}", item.name);
    let path = item.path.clone();
    let depth = item.depth;
    let is_dir = item.is_dir;

    view! {
        row(
            class = "tree-row",
            on:click = move |_| {
                if is_dir && !path.is_empty() {
                    state.send(GuiCommand::ToggleDustDir {
                        path: path.clone(),
                        depth,
                    });
                }
            }
        ) {
            text(class = "tree-size") {{item.size_str.clone()}}
            text(class = "tree-name") {{display_name}}
            text(class = "tree-detail") {{item.detail.clone()}}
        }
    }
}
