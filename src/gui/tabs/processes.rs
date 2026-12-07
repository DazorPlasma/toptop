//! Interactive, virtualized process manager with single-line rows, heat-colored telemetry,
//! live search, grouping, sorting, collapsible inspector drawer, and signal confirmation.

use std::{collections::HashMap, sync::Arc};

use rustix::process::Signal as UnixSignal;
use zgui::prelude::*;
use zgui::reactive::{LocalStorage, RenderEffect};
#[allow(unused_imports)]
use zgui_ui::prelude::{Input, InputProps};
use zgui_ui::virtualize::Virtualize;

use crate::{
    gui::state::GuiState,
    process::{
        ProcessDetailInfo, ProcessInfo, ProcessSortColumn, ProcessTarget,
        group_processes_for_simple_view, matches_process_search, sort_processes,
    },
    process_network::NetworkSource,
    theme::io_gradient_pct,
    utils::{format_bytes_dyn, format_percent},
};

/// Fixed CSS pixel height of each process row (must match `.proc-row` in `style.rs`).
const ROW_HEIGHT: f32 = 32.0;

/// Extra rows mounted above and below the viewport by [`Virtualize`].
const ROW_OVERSCAN: usize = 6;

/// Maximum character count kept for the secondary arguments preview in a table row.
const MAX_ARGS_CHARS: usize = 140;

/// Pre-formatted, immutable presentation model for one row in the process table.
#[derive(Clone)]
struct ProcRowModel {
    /// PID text (`11569` or blank for group headers).
    pid_text: String,
    /// Numeric PID (`0` for group headers).
    pid: u32,
    /// Whether this row is a collapsible application group header.
    is_group_header: bool,
    /// Whether this group header is currently expanded.
    is_expanded: bool,
    /// Application group identifier if this is a group header.
    group_name: Option<String>,
    /// Number of member processes in a group header.
    group_count: usize,
    /// Tree connector prefix (`├─` / `└─`) for expanded child rows.
    tree_prefix: String,
    /// Primary bold process or group title.
    title: String,
    /// Secondary muted single-line arguments preview.
    args: String,
    /// Owning username.
    user: String,
    /// Short 1-char execution state (`R`, `S`, `D`, `Z`, ...).
    state_short: String,
    /// Thread count string.
    threads: String,
    /// Formatted CPU percentage.
    cpu_text: String,
    /// Heat tier key (`"idle"`, `"low"`, ..., `"violet"`) for CPU usage.
    cpu_heat: &'static str,
    /// Formatted resident memory string.
    mem_text: String,
    /// Heat tier key for memory usage.
    mem_heat: &'static str,
    /// Formatted GPU engine utilization string.
    gpu_text: String,
    /// Heat tier key for GPU utilization.
    gpu_heat: &'static str,
    /// Formatted GPU VRAM allocation string.
    vram_text: String,
    /// Heat tier key for VRAM usage.
    vram_heat: &'static str,
    /// Compact disk I/O throughput string.
    io_text: String,
    /// Heat tier key for disk I/O throughput.
    io_heat: &'static str,
    /// Compact network throughput string.
    net_text: String,
    /// Heat tier key for network throughput.
    net_heat: &'static str,
    /// Backing process info for selection, inspection, and signaling.
    info: ProcessInfo,
}

/// Renders the full-height virtualized Processes tab.
#[component]
pub(crate) fn ProcessesTab(
    /// Shared reactive GUI state.
    state: GuiState,
) -> impl IntoView {
    let snap = state.snapshot;
    let query = state.proc_query;
    let advanced = state.proc_advanced;
    let sort_col = state.proc_sort_col;
    let sort_asc = state.proc_sort_asc;
    let expanded = state.proc_expanded_groups;
    let show_detail = state.proc_show_detail;

    // Single-pass reactive row model rebuilt once per telemetry tick, search edit, or sort change.
    let rows: RwSignal<Arc<Vec<ProcRowModel>>, LocalStorage> =
        RwSignal::new_local(Arc::new(Vec::new()));
    let rows_effect = RenderEffect::new(move |_| {
        let s = snap.get();
        let q = query.get();
        let adv = advanced.get();
        let col = sort_col.get();
        let asc = sort_asc.get();
        let exp = expanded.get();

        let mut sorted_buf;
        let base: &[ProcessInfo] = if adv {
            sorted_buf = s.processes.clone();
            sort_processes(&mut sorted_buf, col, asc);
            &sorted_buf
        } else {
            sorted_buf = group_processes_for_simple_view(&s.processes, &exp, col, asc, &q);
            &sorted_buf
        };

        let proc_map: HashMap<u32, &ProcessInfo> = s.processes.iter().map(|p| (p.pid, p)).collect();
        let num_cores = s.core_usages.len().max(1);
        let total_mem_mb = s.mem.total_mem_mb.max(1);
        let vram_total_kb = if s.gpu_metrics.vram_total_mb > 0 {
            s.gpu_metrics.vram_total_mb * 1024
        } else {
            8 * 1024 * 1024
        };

        let filtered_infos: Vec<ProcessInfo> = base
            .iter()
            .filter(|p| adv || p.rss_kb > 0)
            .filter(|p| matches_process_search(p, &q, Some(&proc_map)))
            .cloned()
            .collect();

        let built: Vec<ProcRowModel> = filtered_infos
            .iter()
            .map(|p| build_row_model(p, &exp, num_cores, total_mem_mb, vram_total_kb))
            .collect();

        state.proc_visible_rows.set(Arc::new(filtered_infos));
        rows.set(Arc::new(built));
    });
    on_cleanup_local(move || drop(rows_effect));

    let viewport = NodeRef::new();
    let row_count = Signal::derive_local(move || rows.with(|list| list.len()));
    let virtual_rows = Virtualize::new(viewport, row_count, ROW_HEIGHT, ROW_OVERSCAN);

    let net_header = move || match snap.get().process_net_source {
        NetworkSource::PacketCapture => "NET TCP+UDP",
        NetworkSource::TcpPayload => "TCP NET/s",
        NetworkSource::Unavailable => "NET/s",
    };

    view! {
        column(class = "proc-view") {
            // Pinned top toolbar
            row(class = "proc-toolbar") {
                box(class = "proc-search") {
                    Input(
                        node_ref = state.proc_search_ref,
                        value = query,
                        placeholder = "Filter by process name, PID, user, or command...  (/)",
                    )
                }
                if move || !query.get().is_empty() {
                    control(
                        class = "icon-btn",
                        tabindex = Focus::Sequential,
                        on:click = move |_| query.set(String::new()),
                    ) {
                        "Clear"
                    }
                }

                row(class = "segmented") {
                    control(
                        class = "seg-btn",
                        class:active = move || !advanced.get(),
                        tabindex = Focus::Sequential,
                        on:click = move |_| advanced.set(false),
                    ) {
                        "Grouped"
                    }
                    control(
                        class = "seg-btn",
                        class:active = move || advanced.get(),
                        tabindex = Focus::Sequential,
                        on:click = move |_| advanced.set(true),
                    ) {
                        "All Processes"
                    }
                }

                spacer()

                text(class = "stat-chip") {
                    {move || format!("CPU {}", format_percent(snap.get().global_usage))}
                }
                text(class = "stat-chip") {
                    {move || {
                        let m = snap.get().mem;
                        format!(
                            "RAM {:.1}/{:.1} GiB",
                            m.used_mem_mb as f64 / 1024.0,
                            m.total_mem_mb as f64 / 1024.0
                        )
                    }}
                }
                text(class = "stat-chip") {
                    {move || {
                        let shown = rows.with(|list| list.len());
                        let total = snap.get().processes.len();
                        if shown == total {
                            format!("{total} procs")
                        } else {
                            format!("{shown} rows · {total} procs")
                        }
                    }}
                }
            }

            // Pinned table header + virtualized scrolling body
            column(class = "proc-table-card") {
                row(class = "proc-head") {
                    SortHeader(label = "PID", col = ProcessSortColumn::Pid, class = "pcol-pid", state = state)
                    if move || advanced.get() {
                        SortHeader(label = "USER", col = ProcessSortColumn::User, class = "pcol-user", state = state)
                    }
                    SortHeader(label = "PROCESS", col = ProcessSortColumn::Name, class = "pcol-name", state = state)
                    if move || advanced.get() {
                        SortHeader(label = "ST", col = ProcessSortColumn::State, class = "pcol-state", state = state)
                    }
                    if move || advanced.get() {
                        SortHeader(label = "THR", col = ProcessSortColumn::Threads, class = "pcol-thr", state = state)
                    }
                    SortHeader(label = "CPU%", col = ProcessSortColumn::Cpu, class = "pcol-cpu", state = state)
                    SortHeader(label = "MEM", col = ProcessSortColumn::Mem, class = "pcol-mem", state = state)
                    SortHeader(label = "GPU%", col = ProcessSortColumn::Gpu, class = "pcol-gpu", state = state)
                    SortHeader(label = "VRAM", col = ProcessSortColumn::GpuMem, class = "pcol-vram", state = state)
                    SortHeader(label = "DISK I/O", col = ProcessSortColumn::Io, class = "pcol-io", state = state)
                    control(
                        class = "th-btn pcol-net",
                        class:sorted = move || sort_col.get() == ProcessSortColumn::Net,
                        tabindex = Focus::Sequential,
                        on:click = move |_| state.toggle_sort(ProcessSortColumn::Net),
                    ) {
                        {move || {
                            let base = net_header();
                            if sort_col.get() == ProcessSortColumn::Net {
                                if sort_asc.get() {
                                    format!("{base} ▲")
                                } else {
                                    format!("{base} ▼")
                                }
                            } else {
                                base.to_string()
                            }
                        }}
                    }
                }

                scroll(node_ref = viewport, class = "proc-scroll") {
                    column(
                        style:padding-top = move || Some(format!("{}px", virtual_rows.window().lead)),
                        style:padding-bottom = move || Some(format!("{}px", virtual_rows.window().trail)),
                    ) {
                        for index in move || virtual_rows.indices(), key = |idx: &usize| *idx {
                            VirtualProcessRow(index = index, rows = rows, state = state)
                        }
                    }
                }
            }

            // Collapsible Process Inspector Drawer (only shown when toggled open)
            if move || show_detail.get() && state.proc_detail.get().is_some() {
                ProcessDetailCard(state = state)
            }

            // Pinned Selection & Signal Action Footer Bar
            SelectionFooter(rows = rows, state = state)
        }
    }
}

/// Clickable sortable column header button for the process table.
#[component]
fn SortHeader(
    /// Column display label.
    #[prop(into)]
    label: String,
    /// Sort column enum variant.
    col: ProcessSortColumn,
    /// Width/alignment class.
    #[prop(into)]
    class: String,
    /// Shared GUI state.
    state: GuiState,
) -> impl IntoView {
    let sort_col = state.proc_sort_col;
    let sort_asc = state.proc_sort_asc;
    let full_class = format!("th-btn {class}");

    view! {
        control(
            class = full_class,
            class:sorted = move || sort_col.get() == col,
            tabindex = Focus::Sequential,
            on:click = move |_| state.toggle_sort(col),
        ) {
            {move || {
                if sort_col.get() == col {
                    if sort_asc.get() {
                        format!("{label} ▲")
                    } else {
                        format!("{label} ▼")
                    }
                } else {
                    label.clone()
                }
            }}
        }
    }
}

/// A single virtualized `32px` row reading live metrics reactively by slot index.
#[component]
fn VirtualProcessRow(
    /// Virtualized row index into `rows`.
    index: usize,
    /// Shared list of pre-formatted row models.
    rows: RwSignal<Arc<Vec<ProcRowModel>>, LocalStorage>,
    /// Shared GUI state.
    state: GuiState,
) -> impl IntoView {
    let advanced = state.proc_advanced;
    let selected_pid = state.proc_selected_pid;
    let selected_group = state.proc_selected_group;
    let is_even = index.is_multiple_of(2);

    let is_group = move || rows.with(|l| l.get(index).is_some_and(|r| r.is_group_header));
    let is_selected = move || {
        rows.with(|l| {
            let Some(r) = l.get(index) else {
                return false;
            };
            if r.is_group_header {
                r.group_name.is_some() && selected_group.get() == r.group_name
            } else {
                selected_pid.get() == Some(r.pid)
            }
        })
    };

    view! {
        row(
            class = "proc-row",
            class:even = is_even,
            class:odd = !is_even,
            class:group-header = is_group,
            class:selected = is_selected,
            on:click = move |_| {
                let row = rows.with_untracked(|l| l.get(index).cloned());
                if let Some(r) = row {
                    if r.is_group_header {
                        if let Some(group) = r.group_name.as_deref() {
                            state.select_and_toggle_group(group);
                        }
                    } else {
                        state.select_process(&r.info);
                    }
                }
            }
        ) {
            text(class = "pcol-pid") {
                {move || rows.with(|l| l.get(index).map(|r| r.pid_text.clone()).unwrap_or_default())}
            }

            if move || advanced.get() {
                text(class = "pcol-user") {
                    {move || rows.with(|l| l.get(index).map(|r| r.user.clone()).unwrap_or_default())}
                }
            }

            row(class = "pcol-name") {
                text(
                    class = "proc-chevron",
                    class:hidden = move || !rows.with(|l| l.get(index).is_some_and(|r| r.is_group_header)),
                ) {
                    {move || {
                        rows.with(|l| {
                            l.get(index)
                                .map(|r| if r.is_expanded { "▾" } else { "▸" })
                                .unwrap_or("▸")
                        })
                    }}
                }
                text(
                    class = "proc-prefix",
                    class:hidden = move || rows.with(|l| l.get(index).is_none_or(|r| r.tree_prefix.is_empty())),
                ) {
                    {move || rows.with(|l| l.get(index).map(|r| r.tree_prefix.clone()).unwrap_or_default())}
                }
                text(class = "proc-title") {
                    {move || rows.with(|l| l.get(index).map(|r| r.title.clone()).unwrap_or_default())}
                }
                text(
                    class = "proc-count-badge",
                    class:hidden = move || !rows.with(|l| l.get(index).is_some_and(|r| r.is_group_header)),
                ) {
                    {move || {
                        rows.with(|l| {
                            l.get(index)
                                .map(|r| r.group_count.to_string())
                                .unwrap_or_default()
                        })
                    }}
                }
                text(
                    class = "proc-args",
                    class:hidden = move || rows.with(|l| l.get(index).is_none_or(|r| r.args.is_empty())),
                ) {
                    {move || rows.with(|l| l.get(index).map(|r| r.args.clone()).unwrap_or_default())}
                }
            }

            if move || advanced.get() {
                text(class = "pcol-state") {
                    {move || rows.with(|l| l.get(index).map(|r| r.state_short.clone()).unwrap_or_default())}
                }
            }
            if move || advanced.get() {
                text(class = "pcol-thr") {
                    {move || rows.with(|l| l.get(index).map(|r| r.threads.clone()).unwrap_or_default())}
                }
            }

            text(
                class = "pcol-cpu",
                attr:data-heat = move || rows.with(|l| l.get(index).map(|r| r.cpu_heat.to_owned())),
            ) {
                {move || rows.with(|l| l.get(index).map(|r| r.cpu_text.clone()).unwrap_or_default())}
            }

            text(
                class = "pcol-mem",
                attr:data-heat = move || rows.with(|l| l.get(index).map(|r| r.mem_heat.to_owned())),
            ) {
                {move || rows.with(|l| l.get(index).map(|r| r.mem_text.clone()).unwrap_or_default())}
            }

            text(
                class = "pcol-gpu",
                attr:data-heat = move || rows.with(|l| l.get(index).map(|r| r.gpu_heat.to_owned())),
            ) {
                {move || rows.with(|l| l.get(index).map(|r| r.gpu_text.clone()).unwrap_or_default())}
            }

            text(
                class = "pcol-vram",
                attr:data-heat = move || rows.with(|l| l.get(index).map(|r| r.vram_heat.to_owned())),
            ) {
                {move || rows.with(|l| l.get(index).map(|r| r.vram_text.clone()).unwrap_or_default())}
            }

            text(
                class = "pcol-io",
                attr:data-heat = move || rows.with(|l| l.get(index).map(|r| r.io_heat.to_owned())),
            ) {
                {move || rows.with(|l| l.get(index).map(|r| r.io_text.clone()).unwrap_or_default())}
            }

            text(
                class = "pcol-net",
                attr:data-heat = move || rows.with(|l| l.get(index).map(|r| r.net_heat.to_owned())),
            ) {
                {move || rows.with(|l| l.get(index).map(|r| r.net_text.clone()).unwrap_or_default())}
            }
        }
    }
}

/// Pinned footer bar showing the selected process/group and Details / SIGTERM / SIGKILL actions.
#[component]
fn SelectionFooter(
    /// Current process row list (used to resolve selected group headers).
    rows: RwSignal<Arc<Vec<ProcRowModel>>, LocalStorage>,
    /// Shared GUI state.
    state: GuiState,
) -> impl IntoView {
    let selected_pid = state.proc_selected_pid;
    let selected_group = state.proc_selected_group;
    let show_detail = state.proc_show_detail;
    let snap = state.snapshot;

    let has_selection = move || selected_pid.get().is_some() || selected_group.get().is_some();

    let send_selected_signal = move |signal: UnixSignal, is_kill: bool| {
        let s = snap.get_untracked();
        if let Some(pid) = selected_pid.get_untracked() {
            if let Some(p) = s.processes.iter().find(|p| p.pid == pid) {
                let target = ProcessTarget {
                    pid: p.pid,
                    comm: p.comm.to_string(),
                    name: p.name.to_string(),
                };
                state.request_signal(vec![target], signal, is_kill, &p.name);
            }
        } else if let Some(group) = selected_group.get_untracked() {
            let group_row = rows.with_untracked(|l| {
                l.iter()
                    .find(|r| r.is_group_header && r.group_name.as_deref() == Some(group.as_str()))
                    .map(|r| r.info.clone())
            });
            if let Some(row_info) = group_row {
                let targets = build_targets(&row_info, &s.processes);
                if !targets.is_empty() {
                    state.request_signal(targets, signal, is_kill, &group);
                }
            }
        }
    };

    view! {
        row(class = "proc-footer") {
            if move || !has_selection() {
                text(class = "proc-footer__hint") {
                    "Click a process row to select, click again for full inspector · Click a group row to expand or collapse"
                }
            }

            if move || has_selection() {
                row(class = "proc-footer__summary") {
                    text(class = "proc-title") {
                        {move || {
                            if let Some(pid) = selected_pid.get() {
                                snap.get()
                                    .processes
                                    .iter()
                                    .find(|p| p.pid == pid)
                                    .map(|p| format!("{} (PID {})", p.comm, p.pid))
                                    .unwrap_or_else(|| format!("PID {pid} (exited)"))
                            } else if let Some(group) = selected_group.get() {
                                format!("Group: {group}")
                            } else {
                                String::new()
                            }
                        }}
                    }
                    text(class = "proc-args") {
                        {move || {
                            if let Some(pid) = selected_pid.get() {
                                snap.get()
                                    .processes
                                    .iter()
                                    .find(|p| p.pid == pid)
                                    .map(|p| {
                                        format!(
                                            "{} · {} · CPU {} · MEM {}",
                                            p.user,
                                            p.state,
                                            format_percent(p.cpu_percent),
                                            format_bytes_dyn(p.rss_kb as f64 * 1024.0)
                                        )
                                    })
                                    .unwrap_or_default()
                            } else if let Some(group) = selected_group.get() {
                                rows.with(|l| {
                                    l.iter()
                                        .find(|r| r.is_group_header && r.group_name.as_deref() == Some(group.as_str()))
                                        .map(|r| {
                                            format!(
                                                "{} processes · CPU {} · MEM {}",
                                                r.group_count, r.cpu_text, r.mem_text
                                            )
                                        })
                                        .unwrap_or_default()
                                })
                            } else {
                                String::new()
                            }
                        }}
                    }
                }

                row(class = "time-controls") {
                    if move || selected_pid.get().is_some() {
                        control(
                            class = "icon-btn icon-btn--primary",
                            tabindex = Focus::Sequential,
                            on:click = move |_| show_detail.update(|v| *v = !*v),
                        ) {
                            {move || if show_detail.get() { "Hide Details" } else { "Inspect Details" }}
                        }
                    }
                    control(
                        class = "icon-btn icon-btn--warn",
                        tabindex = Focus::Sequential,
                        on:click = move |_| send_selected_signal(UnixSignal::TERM, false),
                    ) {
                        "SIGTERM"
                    }
                    control(
                        class = "icon-btn icon-btn--danger",
                        tabindex = Focus::Sequential,
                        on:click = move |_| send_selected_signal(UnixSignal::KILL, true),
                    ) {
                        "SIGKILL"
                    }
                    control(
                        class = "icon-btn",
                        tabindex = Focus::Sequential,
                        on:click = move |_| state.clear_process_selection(),
                    ) {
                        "×"
                    }
                }
            }
        }
    }
}

/// Collapsible inline inspector drawer for the currently selected process.
#[component]
fn ProcessDetailCard(
    /// Shared GUI state.
    state: GuiState,
) -> impl IntoView {
    let detail_sig = state.proc_detail;
    let copied = RwSignal::new(false);

    view! {
        column(class = "detail-panel") {
            row(class = "panel__header") {
                column {
                    text(class = "panel__title") {
                        {move || {
                            detail_sig
                                .get()
                                .map(|d| format!("Process Inspector · {} (PID {})", d.info.comm, d.info.pid))
                                .unwrap_or_default()
                        }}
                    }
                    text(class = "panel__subtitle") {
                        {move || {
                            detail_sig
                                .get()
                                .map(|d| {
                                    format!(
                                        "User {} · Parent {} ({}) · State {}",
                                        d.info.user, d.parent_comm, d.info.ppid, d.info.state
                                    )
                                })
                                .unwrap_or_default()
                        }}
                    }
                }
                row(class = "time-controls") {
                    control(
                        class = "icon-btn",
                        tabindex = Focus::Sequential,
                        on:click = move |_| {
                            if let Some(d) = detail_sig.get_untracked() {
                                crate::utils::copy_to_clipboard(&d.cmdline);
                                copied.set(true);
                                let ui_handle = ui();
                                std::thread::spawn(move || {
                                    std::thread::sleep(std::time::Duration::from_secs(2));
                                    ui_handle.post(move || copied.set(false));
                                });
                            }
                        }
                    ) {
                        {move || if copied.get() { "Copied Cmdline!" } else { "Copy Cmdline" }}
                    }
                    control(
                        class = "icon-btn",
                        tabindex = Focus::Sequential,
                        on:click = move |_| state.proc_show_detail.set(false),
                    ) {
                        "Collapse"
                    }
                }
            }

            box(class = "grid-2") {
                column(class = "kv-list") {
                    row(class = "kv-row") {
                        text(class = "kv-key") {"Executable"}
                        text(class = "kv-val") {{move || detail_field(&detail_sig.get(), |d| d.exe_path.clone())}}
                    }
                    row(class = "kv-row") {
                        text(class = "kv-key") {"Working Dir"}
                        text(class = "kv-val") {{move || detail_field(&detail_sig.get(), |d| d.cwd_path.clone())}}
                    }
                    row(class = "kv-row") {
                        text(class = "kv-key") {"Threads / Open FDs"}
                        text(class = "kv-val") {
                            {move || detail_field(&detail_sig.get(), |d| format!("{} threads · {} FDs", d.info.threads, d.open_fds))}
                        }
                    }
                    row(class = "kv-row") {
                        text(class = "kv-key") {"Priority / Nice"}
                        text(class = "kv-val") {
                            {move || detail_field(&detail_sig.get(), |d| format!("prio {} · nice {}", d.priority, d.nice))}
                        }
                    }
                    row(class = "kv-row") {
                        text(class = "kv-key") {"Context Switches"}
                        text(class = "kv-val") {
                            {move || detail_field(&detail_sig.get(), |d| format!("vol {} · invol {}", d.voluntary_ctxt_switches, d.nonvoluntary_ctxt_switches))}
                        }
                    }
                }

                column(class = "kv-list") {
                    row(class = "kv-row") {
                        text(class = "kv-key") {"RSS / Peak (VmHWM)"}
                        text(class = "kv-val") {
                            {move || detail_field(&detail_sig.get(), |d| format!(
                                "{} / {}",
                                format_bytes_dyn(d.info.rss_kb as f64 * 1024.0),
                                format_bytes_dyn(d.vm_hwm_kb as f64 * 1024.0)
                            ))}
                        }
                    }
                    row(class = "kv-row") {
                        text(class = "kv-key") {"Virtual (Size / Peak)"}
                        text(class = "kv-val") {
                            {move || detail_field(&detail_sig.get(), |d| format!(
                                "{} / {}",
                                format_bytes_dyn(d.vm_size_kb as f64 * 1024.0),
                                format_bytes_dyn(d.vm_peak_kb as f64 * 1024.0)
                            ))}
                        }
                    }
                    row(class = "kv-row") {
                        text(class = "kv-key") {"Swap / Data / Stack"}
                        text(class = "kv-val") {
                            {move || detail_field(&detail_sig.get(), |d| format!(
                                "{} · {} · {}",
                                format_bytes_dyn(d.vm_swap_kb as f64 * 1024.0),
                                format_bytes_dyn(d.vm_data_kb as f64 * 1024.0),
                                format_bytes_dyn(d.vm_stk_kb as f64 * 1024.0)
                            ))}
                        }
                    }
                    row(class = "kv-row") {
                        text(class = "kv-key") {"Code / Shared Libs"}
                        text(class = "kv-val") {
                            {move || detail_field(&detail_sig.get(), |d| format!(
                                "{} · {}",
                                format_bytes_dyn(d.vm_exe_kb as f64 * 1024.0),
                                format_bytes_dyn(d.vm_lib_kb as f64 * 1024.0)
                            ))}
                        }
                    }
                }
            }

            box(class = "mono-box") {
                text {{move || detail_field(&detail_sig.get(), |d| d.cmdline.clone())}}
            }
        }
    }
}

/// Converts a [`ProcessInfo`] row into a pre-formatted [`ProcRowModel`].
fn build_row_model(
    p: &ProcessInfo,
    expanded_groups: &std::collections::HashSet<String>,
    num_cores: usize,
    total_mem_mb: u64,
    vram_total_kb: u64,
) -> ProcRowModel {
    let is_expanded = p
        .group_name
        .as_ref()
        .is_some_and(|g| expanded_groups.contains(g));

    let (tree_prefix, title, args) = split_process_label(&p.name, p.is_group_header);

    let pid_text = if p.is_group_header {
        String::new()
    } else {
        p.pid.to_string()
    };

    let cpu_text = if p.cpu_percent <= 0.0 {
        "0%".to_string()
    } else {
        format_percent(p.cpu_percent)
    };
    let cpu_heat = if p.cpu_percent <= 0.0 {
        "idle"
    } else {
        cpu_heat_tier(p.cpu_percent, num_cores)
    };

    let mem_pct = ((p.rss_kb as f64 / 1024.0) / total_mem_mb as f64 * 100.0).clamp(0.0, 100.0);
    let mem_text = if p.rss_kb == 0 {
        "—".to_string()
    } else {
        format_bytes_dyn(p.rss_kb as f64 * 1024.0)
    };
    let mem_heat = if p.rss_kb == 0 {
        "idle"
    } else {
        heat_tier((mem_pct * 2.5).min(100.0))
    };

    let (gpu_text, gpu_heat) = match p.gpu_percent {
        Some(pct) if pct > 0.0 => (format_percent(pct), heat_tier(pct)),
        Some(_) => ("0%".to_string(), "idle"),
        None => ("—".to_string(), "na"),
    };

    let (vram_text, vram_heat) = match p.gpu_mem_kb {
        Some(kb) if kb > 0 => {
            let pct = (kb as f64 / vram_total_kb as f64 * 100.0).clamp(0.0, 100.0);
            (format_bytes_dyn(kb as f64 * 1024.0), heat_tier((pct * 2.0).min(100.0)))
        }
        Some(_) => ("0 B".to_string(), "idle"),
        None => ("—".to_string(), "na"),
    };

    let io_max = p.read_speed.max(p.write_speed);
    let (io_text, io_heat) = if io_max <= 0.0 {
        ("—".to_string(), "idle")
    } else {
        let txt = match (p.read_speed > 0.0, p.write_speed > 0.0) {
            (true, true) => format!(
                "R {} W {}",
                compact_rate(p.read_speed),
                compact_rate(p.write_speed)
            ),
            (true, false) => format!("R {}/s", compact_rate(p.read_speed)),
            (false, true) => format!("W {}/s", compact_rate(p.write_speed)),
            (false, false) => "—".to_string(),
        };
        (txt, heat_tier(io_gradient_pct(io_max)))
    };

    let (net_text, net_heat) = match (p.net_rx_speed, p.net_tx_speed) {
        (Some(rx), Some(tx)) => {
            let max = rx.max(tx);
            let plus = if p.net_partial { "+" } else { "" };
            if max <= 0.0 {
                (format!("—{plus}"), "idle")
            } else {
                let txt = format!("↓{} ↑{}{plus}", compact_rate(rx), compact_rate(tx));
                (txt, heat_tier(io_gradient_pct(max)))
            }
        }
        _ => ("—".to_string(), "na"),
    };

    let state_short = p
        .state
        .chars()
        .next()
        .map(|c| c.to_string())
        .unwrap_or_else(|| "?".to_string());

    ProcRowModel {
        pid_text,
        pid: p.pid,
        is_group_header: p.is_group_header,
        is_expanded,
        group_name: p.group_name.clone(),
        group_count: p.grouped_pids.len(),
        tree_prefix,
        title,
        args,
        user: p.user.to_string(),
        state_short,
        threads: p.threads.to_string(),
        cpu_text,
        cpu_heat,
        mem_text,
        mem_heat,
        gpu_text,
        gpu_heat,
        vram_text,
        vram_heat,
        io_text,
        io_heat,
        net_text,
        net_heat,
        info: p.clone(),
    }
}

/// Splits a raw process label into `(tree_prefix, bold_title, truncated_args)`.
fn split_process_label(raw: &str, is_group_header: bool) -> (String, String, String) {
    let mut trimmed = raw.trim_start();
    let mut tree_prefix = String::new();

    if let Some(rest) = trimmed.strip_prefix("▶ ").or_else(|| trimmed.strip_prefix("▼ ")) {
        trimmed = rest.trim_start();
    } else if let Some(rest) = trimmed.strip_prefix("├─ ") {
        tree_prefix = "├─".to_string();
        trimmed = rest.trim_start();
    } else if let Some(rest) = trimmed.strip_prefix("└─ ") {
        tree_prefix = "└─".to_string();
        trimmed = rest.trim_start();
    }

    if is_group_header {
        return (tree_prefix, trimmed.to_string(), String::new());
    }

    let mut parts = trimmed.splitn(2, char::is_whitespace);
    let first = parts.next().unwrap_or(trimmed);
    let rest = parts.next().map(str::trim_start).unwrap_or("");

    if rest.is_empty() {
        return (tree_prefix, first.to_string(), String::new());
    }

    // Keep short script names attached to common interpreters (e.g. `python3 app.py`).
    let is_interpreter = matches!(
        first,
        "python" | "python3" | "node" | "sh" | "bash" | "fish" | "zsh" | "ruby" | "perl" | "java"
    );
    if is_interpreter {
        let mut rest_parts = rest.splitn(2, char::is_whitespace);
        if let Some(second) = rest_parts.next()
            && !second.starts_with('-')
        {
            let tail = rest_parts.next().map(str::trim_start).unwrap_or("");
            return (
                tree_prefix,
                format!("{first} {second}"),
                truncate_chars(tail, MAX_ARGS_CHARS),
            );
        }
    }

    (
        tree_prefix,
        first.to_string(),
        truncate_chars(rest, MAX_ARGS_CHARS),
    )
}

/// Truncates `text` to at most `max_chars` Unicode scalar values, appending `…` if truncated.
fn truncate_chars(text: &str, max_chars: usize) -> String {
    let mut chars = text.chars();
    let mut out = String::with_capacity(text.len().min(max_chars + 4));
    for _ in 0..max_chars {
        if let Some(c) = chars.next() {
            out.push(c);
        } else {
            return out;
        }
    }
    if chars.next().is_some() {
        out.push('…');
    }
    out
}

/// Formats a byte rate concisely without trailing spaces (e.g. `1.2M`, `340K`, `512B`).
fn compact_rate(bytes_per_sec: f64) -> String {
    if bytes_per_sec >= 1024.0 * 1024.0 * 1024.0 {
        format!("{:.1}G", bytes_per_sec / (1024.0 * 1024.0 * 1024.0))
    } else if bytes_per_sec >= 1024.0 * 1024.0 {
        format!("{:.1}M", bytes_per_sec / (1024.0 * 1024.0))
    } else if bytes_per_sec >= 1024.0 {
        format!("{:.0}K", bytes_per_sec / 1024.0)
    } else {
        format!("{:.0}B", bytes_per_sec)
    }
}

/// Maps a `0..=100` intensity percentage to a static `data-heat` CSS attribute key.
fn heat_tier(pct: f64) -> &'static str {
    let pct = pct.clamp(0.0, 100.0);
    if pct <= 15.0 {
        "low"
    } else if pct <= 35.0 {
        "med"
    } else if pct <= 60.0 {
        "warm"
    } else if pct <= 82.0 {
        "high"
    } else {
        "crit"
    }
}

/// Maps process CPU usage to a static `data-heat` tier, escalating to `"violet"` for multi-core load.
fn cpu_heat_tier(cpu_pct: f64, num_cores: usize) -> &'static str {
    let total_capacity = (num_cores.max(1) as f64) * 100.0;
    if cpu_pct > 0.80 * total_capacity {
        "violet"
    } else if cpu_pct > 100.0 {
        "crit"
    } else {
        heat_tier(cpu_pct)
    }
}

/// Builds validated [`ProcessTarget`] entries for either a single process or an application group.
fn build_targets(row: &ProcessInfo, all_procs: &[ProcessInfo]) -> Vec<ProcessTarget> {
    if row.is_group_header && !row.grouped_pids.is_empty() {
        row.grouped_pids
            .iter()
            .filter_map(|&pid| all_procs.iter().find(|p| p.pid == pid))
            .map(|p| ProcessTarget {
                pid: p.pid,
                comm: p.comm.to_string(),
                name: p.name.to_string(),
            })
            .collect()
    } else {
        vec![ProcessTarget {
            pid: row.pid,
            comm: row.comm.to_string(),
            name: row.name.to_string(),
        }]
    }
}

/// Extracts a formatted field from an optional [`ProcessDetailInfo`], falling back to `"N/A"`.
fn detail_field(
    detail: &Option<ProcessDetailInfo>,
    f: impl FnOnce(&ProcessDetailInfo) -> String,
) -> String {
    detail
        .as_ref()
        .map(f)
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "N/A".to_string())
}
