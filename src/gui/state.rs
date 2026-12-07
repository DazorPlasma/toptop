//! Reactive state and background telemetry worker for the `zgui` desktop interface.
//!
//! All `/proc`, `sysfs`, socket, and `dust` collection runs on dedicated background
//! threads so the UI thread stays responsive at 60+ FPS. Snapshots and scanner results
//! are delivered back onto the UI thread through [`zgui::prelude::ui`] (`Ui::post`).

use std::{
    collections::{HashMap, HashSet},
    sync::{
        Arc,
        atomic::{AtomicU32, Ordering},
        mpsc::{Receiver, Sender, channel},
    },
    time::{Duration, Instant},
};

use rustix::process::Signal;
use zgui::prelude::*;
use zgui::reactive::LocalStorage;
use zgui::task::Ui;

use crate::{
    process::{
        ADVANCED_SORT_COLUMNS, NORMAL_SORT_COLUMNS, ProcessDetailInfo, ProcessErrorPopup,
        ProcessInfo, ProcessKillConfirmation, ProcessSortColumn, ProcessTarget,
        read_process_detail, read_processes, sort_processes, validate_process_target,
    },
    process_network::ProcessNetworkCollector,
    snapshot::{MetricSample, Snapshot},
    system::{
        CpuTicks, DnsResolver, PackageStorageCategory, PackageStorageItem, calculate_usage,
        get_cpu_model, get_ram_info, get_users, read_battery, read_cpu_freq_info, read_cpu_temp,
        read_cpu_ticks, read_disk_io, read_disk_mounts, read_dust_path, read_dust_storage,
        read_gpu_metrics, read_memory, read_network_connections, read_network_interfaces,
        read_package_storage_categories, read_ram_temp, read_system_general_info,
    },
    theme::io_gradient_pct,
};

/// Interval between live telemetry ticks.
pub(crate) const TICK_INTERVAL: Duration = Duration::from_secs(2);

/// Initial warmup delay between two `/proc/stat` reads so startup CPU usage has a delta.
const CPU_WARMUP: Duration = Duration::from_millis(100);

/// Maximum number of historical snapshots kept for time-travel scrubbing.
const MAX_SNAPSHOTS: usize = 300;

/// Grace period after sending a process signal before refreshing the process list.
const KILL_SETTLE: Duration = Duration::from_millis(50);

/// The six top-level navigation tabs in the desktop GUI.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum GuiTab {
    /// System overview dashboard.
    General,
    /// Process manager table and inspector.
    Processes,
    /// CPU and RAM telemetry and charts.
    CpuRam,
    /// GPU telemetry, clocks, thermals, and driver stack.
    Gpu,
    /// Network interfaces and active connections.
    Network,
    /// Disks, mounts, and storage breakdown.
    Disks,
}

impl GuiTab {
    /// All tabs in display order with their labels and shortcut numbers.
    pub(crate) const ALL: [(GuiTab, &'static str, &'static str); 6] = [
        (GuiTab::General, "General", "1"),
        (GuiTab::Processes, "Processes", "2"),
        (GuiTab::CpuRam, "CPU / RAM", "3"),
        (GuiTab::Gpu, "GPU", "4"),
        (GuiTab::Network, "Network", "5"),
        (GuiTab::Disks, "Disks", "6"),
    ];

    /// Position of this tab in display order.
    fn index(self) -> usize {
        Self::ALL.iter().position(|(t, _, _)| *t == self).unwrap_or(0)
    }

    /// Next tab in display order, wrapping from last to first.
    pub(crate) fn next(self) -> Self {
        Self::ALL[(self.index() + 1) % Self::ALL.len()].0
    }

    /// Previous tab in display order, wrapping from first to last.
    pub(crate) fn prev(self) -> Self {
        Self::ALL[(self.index() + Self::ALL.len() - 1) % Self::ALL.len()].0
    }
}

/// Commands dispatched from UI controls to the background telemetry worker.
#[derive(Debug)]
pub(crate) enum GuiCommand {
    /// Toggle live polling pause/resume.
    TogglePause,
    /// Step one snapshot backward in history (pausing live updates).
    TravelBack,
    /// Step one snapshot forward in history.
    TravelForward,
    /// Resume live polling and jump to the latest snapshot.
    JumpLive,
    /// Update process table sorting column and direction.
    SetSort(ProcessSortColumn, bool),
    /// Validate and deliver a Unix signal to the target processes.
    SendSignal {
        /// Processes to validate and signal.
        targets: Vec<ProcessTarget>,
        /// Signal to deliver (`Signal::TERM` or `Signal::KILL`).
        signal: Signal,
    },
    /// Start a root-level `dust` scan for the `"All"` storage category.
    ScanDustRoot,
    /// Expand or collapse a directory in the `"All"` storage tree.
    ToggleDustDir {
        /// Absolute directory path.
        path: String,
        /// Depth of the directory in the tree.
        depth: usize,
    },
}

/// Reactive GUI state shared across all views via `Copy` signal handles.
#[derive(Clone, Copy)]
pub(crate) struct GuiState {
    /// Currently selected top-level tab.
    pub(crate) active_tab: RwSignal<GuiTab>,
    /// Currently viewed telemetry snapshot (live or historical).
    pub(crate) snapshot: RwSignal<Arc<Snapshot>>,
    /// Marketing CPU model string detected once at startup.
    pub(crate) cpu_model: RwSignal<String>,
    /// Whether live polling is currently paused.
    pub(crate) paused: RwSignal<bool>,
    /// Zero-based index of the currently viewed snapshot in history.
    pub(crate) snapshot_idx: RwSignal<usize>,
    /// Total number of recorded snapshots in the history ring.
    pub(crate) snapshot_total: RwSignal<usize>,

    /// Process search input text bound to the `Input` widget.
    pub(crate) proc_query: RwSignal<String, LocalStorage>,
    /// DOM handle for the process search `Input` so `/` can focus it.
    pub(crate) proc_search_ref: NodeRef,
    /// Snapshot of currently visible, filtered, sorted process rows for keyboard navigation.
    pub(crate) proc_visible_rows: RwSignal<Arc<Vec<ProcessInfo>>, LocalStorage>,
    /// Whether the advanced all-columns process view is enabled.
    pub(crate) proc_advanced: RwSignal<bool>,
    /// Current process sort column.
    pub(crate) proc_sort_col: RwSignal<ProcessSortColumn>,
    /// Current process sort direction (`true` for ascending).
    pub(crate) proc_sort_asc: RwSignal<bool>,
    /// Expanded application group names in Simple mode.
    pub(crate) proc_expanded_groups: RwSignal<HashSet<String>>,
    /// Selected PID in the process table, if a single process row is active.
    pub(crate) proc_selected_pid: RwSignal<Option<u32>>,
    /// Selected application group name, if a group header row is active.
    pub(crate) proc_selected_group: RwSignal<Option<String>>,
    /// Whether the inline process detail inspector drawer is expanded.
    pub(crate) proc_show_detail: RwSignal<bool>,
    /// Loaded process detail info for [`Self::proc_selected_pid`].
    pub(crate) proc_detail: RwSignal<Option<ProcessDetailInfo>>,
    /// Pending kill confirmation dialog state.
    pub(crate) kill_confirmation: RwSignal<Option<ProcessKillConfirmation>>,
    /// Pending validation error modal state.
    pub(crate) error_popup: RwSignal<Option<ProcessErrorPopup>>,

    /// Detected package/storage categories (`"All"` first).
    pub(crate) storage_categories: RwSignal<Vec<PackageStorageCategory>>,
    /// Currently selected storage category tab index.
    pub(crate) disk_sub_tab: RwSignal<usize>,
    /// Whether hidden / small (<4 KB) entries are shown in the `"All"` storage tree.
    pub(crate) disk_show_hidden: RwSignal<bool>,
    /// Whether a root-level `dust` scan is currently running.
    pub(crate) is_dust_scanning: RwSignal<bool>,

    /// Temporary feedback badge after copying system overview.
    pub(crate) copied_feedback: RwSignal<bool>,

    /// Channel sender to the background telemetry worker.
    cmd_tx: RwSignal<Sender<GuiCommand>, LocalStorage>,
    /// Atomic mirror of the inspected PID so the background worker can refresh details off-thread.
    inspected_pid: RwSignal<Arc<AtomicU32>, LocalStorage>,
}

impl GuiState {
    /// Initializes all reactive signals and spawns the background telemetry worker.
    pub(crate) fn init() -> Self {
        let (cmd_tx, cmd_rx) = channel();
        let inspected_pid = Arc::new(AtomicU32::new(0));
        let inspected_pid_worker = Arc::clone(&inspected_pid);

        let state = Self {
            active_tab: RwSignal::new(GuiTab::General),
            snapshot: RwSignal::new(Arc::new(Snapshot::default())),
            cpu_model: RwSignal::new(String::from("Detecting CPU...")),
            paused: RwSignal::new(false),
            snapshot_idx: RwSignal::new(0),
            snapshot_total: RwSignal::new(1),
            proc_query: RwSignal::new_local(String::new()),
            proc_search_ref: NodeRef::new(),
            proc_visible_rows: RwSignal::new_local(Arc::new(Vec::new())),
            proc_advanced: RwSignal::new(false),
            proc_sort_col: RwSignal::new(ProcessSortColumn::Mem),
            proc_sort_asc: RwSignal::new(false),
            proc_expanded_groups: RwSignal::new(HashSet::new()),
            proc_selected_pid: RwSignal::new(None),
            proc_selected_group: RwSignal::new(None),
            proc_show_detail: RwSignal::new(false),
            proc_detail: RwSignal::new(None),
            storage_categories: RwSignal::new(vec![all_category()]),
            disk_sub_tab: RwSignal::new(0),
            disk_show_hidden: RwSignal::new(false),
            is_dust_scanning: RwSignal::new(false),
            copied_feedback: RwSignal::new(false),
            kill_confirmation: RwSignal::new(None),
            error_popup: RwSignal::new(None),
            cmd_tx: RwSignal::new_local(cmd_tx),
            inspected_pid: RwSignal::new_local(inspected_pid),
        };

        let ui_handle = ui();
        std::thread::spawn(move || telemetry_worker(state, ui_handle, cmd_rx, inspected_pid_worker));

        state
    }

    /// Sends a command to the background telemetry worker, applying optimistic UI state
    /// updates immediately so controls respond with zero polling lag.
    pub(crate) fn send(&self, cmd: GuiCommand) {
        match &cmd {
            GuiCommand::TogglePause => self.paused.update(|p| *p = !*p),
            GuiCommand::TravelBack | GuiCommand::TravelForward => self.paused.set(true),
            GuiCommand::JumpLive => self.paused.set(false),
            _ => {}
        }
        self.cmd_tx.with_untracked(|tx| {
            let _ = tx.send(cmd);
        });
    }

    /// Selects a process sort column, toggling direction if already selected.
    pub(crate) fn toggle_sort(&self, col: ProcessSortColumn) {
        let (next_col, next_asc) = if self.proc_sort_col.get_untracked() == col {
            (col, !self.proc_sort_asc.get_untracked())
        } else {
            (col, matches!(col, ProcessSortColumn::Name | ProcessSortColumn::User | ProcessSortColumn::Pid))
        };
        self.proc_sort_col.set(next_col);
        self.proc_sort_asc.set(next_asc);
        self.send(GuiCommand::SetSort(next_col, next_asc));
    }

    /// Selects a single process row immediately and loads its `/proc` details off the UI thread;
    /// clicking the already-selected row toggles the expanded inspector drawer.
    pub(crate) fn select_process(&self, proc_info: &ProcessInfo) {
        self.proc_selected_group.set(None);
        if self.proc_selected_pid.get_untracked() == Some(proc_info.pid) {
            self.proc_show_detail.update(|v| *v = !*v);
            return;
        }
        let pid = proc_info.pid;
        self.proc_selected_pid.set(Some(pid));
        self.inspected_pid
            .with_untracked(|slot| slot.store(pid, Ordering::Relaxed));

        let snap = self.snapshot.get_untracked();
        let is_historical =
            self.snapshot_idx.get_untracked() + 1 < self.snapshot_total.get_untracked();
        let proc_owned = proc_info.clone();
        let ui_handle = ui();
        let selected_pid = self.proc_selected_pid;
        let detail_sig = self.proc_detail;

        std::thread::spawn(move || {
            let proc_map: HashMap<u32, &ProcessInfo> =
                snap.processes.iter().map(|p| (p.pid, p)).collect();
            let detail = read_process_detail(&proc_owned, &proc_map, is_historical);
            ui_handle.post(move || {
                if selected_pid.get_untracked() == Some(pid) {
                    detail_sig.set(Some(detail));
                }
            });
        });
    }

    /// Selects an application group header row and toggles its expanded/collapsed state.
    pub(crate) fn select_and_toggle_group(&self, group_name: &str) {
        self.proc_selected_pid.set(None);
        self.inspected_pid
            .with_untracked(|slot| slot.store(0, Ordering::Relaxed));
        self.proc_detail.set(None);
        self.proc_show_detail.set(false);
        self.proc_selected_group.set(Some(group_name.to_string()));
        let key = group_name.to_string();
        self.proc_expanded_groups.update(|set| {
            if !set.remove(&key) {
                set.insert(key);
            }
        });
    }

    /// Cycles the process sort column by `direction` (`-1` left, `+1` right).
    pub(crate) fn cycle_sort_column(&self, direction: isize) {
        let cols: &[ProcessSortColumn] = if self.proc_advanced.get_untracked() {
            &ADVANCED_SORT_COLUMNS
        } else {
            &NORMAL_SORT_COLUMNS
        };
        let cur = self.proc_sort_col.get_untracked();
        let cur_idx = cols.iter().position(|&c| c == cur).unwrap_or(0);
        let next_idx = (cur_idx as isize + direction).rem_euclid(cols.len() as isize) as usize;
        let next_col = cols[next_idx];
        let asc = self.proc_sort_asc.get_untracked();
        self.proc_sort_col.set(next_col);
        self.send(GuiCommand::SetSort(next_col, asc));
    }

    /// Reverses the current process table sort direction.
    pub(crate) fn reverse_sort(&self) {
        let next_asc = !self.proc_sort_asc.get_untracked();
        let col = self.proc_sort_col.get_untracked();
        self.proc_sort_asc.set(next_asc);
        self.send(GuiCommand::SetSort(col, next_asc));
    }

    /// Toggles between Simple (grouped) and Advanced (all processes) mode.
    pub(crate) fn toggle_advanced_processes(&self) {
        let next_adv = !self.proc_advanced.get_untracked();
        self.proc_advanced.set(next_adv);
        if !next_adv && !NORMAL_SORT_COLUMNS.contains(&self.proc_sort_col.get_untracked()) {
            self.proc_sort_col.set(ProcessSortColumn::Mem);
            self.send(GuiCommand::SetSort(
                ProcessSortColumn::Mem,
                self.proc_sort_asc.get_untracked(),
            ));
        }
    }

    /// Moves the keyboard selection in the process table by `delta` rows.
    pub(crate) fn move_process_selection(&self, delta: isize) {
        let rows = self.proc_visible_rows.get_untracked();
        if rows.is_empty() {
            return;
        }
        let current_idx = self.current_process_row_index(&rows);
        let base = current_idx.map(|i| i as isize).unwrap_or(if delta > 0 { -1 } else { 1 });
        let next_idx = (base + delta).clamp(0, (rows.len() - 1) as isize) as usize;
        self.select_row_without_toggle(&rows[next_idx]);
    }

    /// Selects the first (`last = false`) or last (`last = true`) visible process row.
    pub(crate) fn select_process_edge(&self, last: bool) {
        let rows = self.proc_visible_rows.get_untracked();
        let target = if last { rows.last() } else { rows.first() };
        if let Some(row) = target {
            self.select_row_without_toggle(row);
        }
    }

    /// Activates the currently selected process row (`Enter`): toggles group expansion or opens details.
    pub(crate) fn activate_selected_process(&self) {
        if let Some(group) = self.proc_selected_group.get_untracked() {
            self.select_and_toggle_group(&group);
        } else if self.proc_selected_pid.get_untracked().is_some() {
            self.proc_show_detail.update(|v| *v = !*v);
        }
    }

    /// Sends `SIGTERM` or `SIGKILL` (via confirmation modal) to the currently selected process or group.
    pub(crate) fn signal_selected_process(&self, signal: Signal, is_kill: bool) {
        let snap = self.snapshot.get_untracked();
        if let Some(pid) = self.proc_selected_pid.get_untracked() {
            if let Some(p) = snap.processes.iter().find(|p| p.pid == pid) {
                let target = ProcessTarget {
                    pid: p.pid,
                    comm: p.comm.to_string(),
                    name: p.name.to_string(),
                };
                self.request_signal(vec![target], signal, is_kill, &p.name);
            }
        } else if let Some(group) = self.proc_selected_group.get_untracked() {
            let rows = self.proc_visible_rows.get_untracked();
            if let Some(row) = rows
                .iter()
                .find(|r| r.is_group_header && r.group_name.as_deref() == Some(group.as_str()))
            {
                let targets: Vec<ProcessTarget> = row
                    .grouped_pids
                    .iter()
                    .filter_map(|&pid| snap.processes.iter().find(|p| p.pid == pid))
                    .map(|p| ProcessTarget {
                        pid: p.pid,
                        comm: p.comm.to_string(),
                        name: p.name.to_string(),
                    })
                    .collect();
                if !targets.is_empty() {
                    self.request_signal(targets, signal, is_kill, &group);
                }
            }
        }
    }

    /// Cycles the active storage category sub-tab on the Disks view.
    pub(crate) fn cycle_storage_category(&self, direction: isize) {
        let len = self.storage_categories.with_untracked(Vec::len);
        if len == 0 {
            return;
        }
        let cur = self.disk_sub_tab.get_untracked() as isize;
        let next = (cur + direction).rem_euclid(len as isize) as usize;
        self.disk_sub_tab.set(next);
    }

    /// Finds the index of the currently selected process or group inside `rows`.
    fn current_process_row_index(&self, rows: &[ProcessInfo]) -> Option<usize> {
        if let Some(pid) = self.proc_selected_pid.get_untracked() {
            rows.iter().position(|r| !r.is_group_header && r.pid == pid)
        } else if let Some(group) = self.proc_selected_group.get_untracked() {
            rows.iter()
                .position(|r| r.is_group_header && r.group_name.as_deref() == Some(group.as_str()))
        } else {
            None
        }
    }

    /// Selects a process or group row for keyboard navigation without toggling expansion/details.
    fn select_row_without_toggle(&self, row: &ProcessInfo) {
        if row.is_group_header {
            self.proc_selected_pid.set(None);
            self.inspected_pid
                .with_untracked(|slot| slot.store(0, Ordering::Relaxed));
            self.proc_detail.set(None);
            self.proc_show_detail.set(false);
            self.proc_selected_group.set(row.group_name.clone());
        } else {
            let pid = row.pid;
            self.proc_selected_group.set(None);
            if self.proc_selected_pid.get_untracked() == Some(pid) {
                return;
            }
            self.proc_selected_pid.set(Some(pid));
            self.inspected_pid
                .with_untracked(|slot| slot.store(pid, Ordering::Relaxed));

            let snap = self.snapshot.get_untracked();
            let is_historical =
                self.snapshot_idx.get_untracked() + 1 < self.snapshot_total.get_untracked();
            let proc_owned = row.clone();
            let ui_handle = ui();
            let selected_pid = self.proc_selected_pid;
            let detail_sig = self.proc_detail;
            std::thread::spawn(move || {
                let proc_map: HashMap<u32, &ProcessInfo> =
                    snap.processes.iter().map(|p| (p.pid, p)).collect();
                let detail = read_process_detail(&proc_owned, &proc_map, is_historical);
                ui_handle.post(move || {
                    if selected_pid.get_untracked() == Some(pid) {
                        detail_sig.set(Some(detail));
                    }
                });
            });
        }
    }

    /// Clears the current process or group selection and closes the detail drawer.
    pub(crate) fn clear_process_selection(&self) {
        self.proc_selected_pid.set(None);
        self.inspected_pid
            .with_untracked(|slot| slot.store(0, Ordering::Relaxed));
        self.proc_selected_group.set(None);
        self.proc_show_detail.set(false);
        self.proc_detail.set(None);
    }

    /// Validates targets and opens the kill confirmation modal (or error popup on mismatch).
    pub(crate) fn request_signal(
        &self,
        targets: Vec<ProcessTarget>,
        signal: Signal,
        is_kill: bool,
        display_name: &str,
    ) {
        for target in &targets {
            if let Err(err_msg) = validate_process_target(target) {
                self.error_popup.set(Some(ProcessErrorPopup {
                    title: "Process Validation Error".to_string(),
                    message_lines: vec![
                        err_msg,
                        "Action cancelled to protect unintended processes.".to_string(),
                    ],
                }));
                return;
            }
        }
        let pids = targets.iter().map(|t| t.pid).collect();
        self.kill_confirmation.set(Some(ProcessKillConfirmation {
            targets,
            pids,
            process_name: crate::process::strip_tree_markers(display_name).to_string(),
            signal,
            is_kill,
        }));
    }

    /// Confirms the pending kill dialog and sends the signal command to the worker.
    pub(crate) fn confirm_kill(&self) {
        if let Some(conf) = self.kill_confirmation.get_untracked() {
            self.kill_confirmation.set(None);
            self.send(GuiCommand::SendSignal {
                targets: conf.targets,
                signal: conf.signal,
            });
        }
    }

    /// Copies the system overview summary to the system clipboard and flashes feedback.
    pub(crate) fn copy_overview(&self) {
        let snap = self.snapshot.get_untracked();
        let cpu_model = self.cpu_model.get_untracked();
        let text = crate::ui::format_system_overview_copy_text(
            &snap.sys_info,
            &cpu_model,
            &snap.gpu_metrics,
            &snap.ram_info,
        );
        crate::utils::copy_to_clipboard(&text);
        self.copied_feedback.set(true);

        let copied = self.copied_feedback;
        let ui_handle = ui();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_secs(2));
            ui_handle.post(move || copied.set(false));
        });
    }
}

/// Message carrying children discovered by a lazy directory-tree scan.
type DustTreeMessage = (String, Vec<PackageStorageItem>);

/// Returns an empty `"All"` placeholder category for the Disks tab.
fn all_category() -> PackageStorageCategory {
    PackageStorageCategory {
        name: "All".to_string(),
        total_str: String::new(),
        items: Vec::new(),
    }
}

/// Background worker thread that collects telemetry, maintains the time-travel
/// snapshot ring, handles storage scanners, and executes process signals.
fn telemetry_worker(
    state: GuiState,
    ui_handle: Ui,
    cmd_rx: Receiver<GuiCommand>,
    inspected_pid: Arc<AtomicU32>,
) {
    let cpu_model = get_cpu_model();
    let users = get_users();
    let dns_resolver = DnsResolver::new();

    let mut io_buf = String::with_capacity(8192);
    let mut prev_ticks = Vec::with_capacity(32);
    let mut curr_ticks = Vec::with_capacity(32);
    read_cpu_ticks(&mut io_buf, &mut prev_ticks);
    std::thread::sleep(CPU_WARMUP);
    read_cpu_ticks(&mut io_buf, &mut curr_ticks);

    let (global_usage, core_usages) = compute_cpu_usage(&prev_ticks, &curr_ticks);

    let mut prev_net = HashMap::new();
    let net_ifaces = read_network_interfaces(&mut prev_net, 0.0);
    let mut prev_disk = HashMap::new();
    let disk_mounts = read_disk_mounts();
    let disk_io = read_disk_io(&mut prev_disk, 0.0);

    let mem = read_memory(&mut io_buf);
    let mut prev_procs = HashMap::new();
    let mut last_process_sample = Instant::now();
    let mut processes = read_processes(&mut prev_procs, &users, 0.0);
    let mut process_network = ProcessNetworkCollector::new();
    let process_net_source = process_network.sample(&mut processes);
    let mut sort_col = ProcessSortColumn::Mem;
    let mut sort_asc = false;
    sort_processes(&mut processes, sort_col, sort_asc);

    let gpu_metrics = read_gpu_metrics();
    let net_connections = read_network_connections(&dns_resolver);
    let sys_info = read_system_general_info();
    let battery = read_battery();
    let ram_info = get_ram_info(mem.total_mem_mb, &cpu_model);
    let (cpu_cur_mhz, cpu_min_mhz, cpu_max_mhz) = read_cpu_freq_info();

    let mut live = Snapshot {
        sys_info,
        battery,
        global_usage,
        core_usages,
        cpu_cur_mhz,
        cpu_min_mhz,
        cpu_max_mhz,
        cpu_temp: read_cpu_temp(),
        ram_temp: read_ram_temp(),
        mem,
        ram_info,
        gpu_metrics,
        net_ifaces,
        net_connections,
        disk_io,
        disk_mounts,
        processes,
        process_net_source,
        ..Snapshot::default()
    };

    live.history.seed(
        live.global_usage,
        live.mem_used_pct(),
        live.swap_used_pct(),
        live.gpu_metrics
            .utilization_available
            .then_some(live.gpu_metrics.utilization_pct),
        live.vram_used_pct(),
    );

    let mut first_snapshot = live.historical_copy();
    first_snapshot.materialize_history();
    let mut snapshots = vec![first_snapshot];
    let mut snapshot_idx = 0usize;
    let mut paused = false;

    // Publish initial startup snapshot and CPU model to the UI.
    let initial_snap = Arc::new(snapshots[0].clone());
    let initial_model = cpu_model.clone();
    ui_handle.post(move || {
        state.cpu_model.set(initial_model);
        state.snapshot.set(initial_snap);
        state.snapshot_idx.set(0);
        state.snapshot_total.set(1);
    });

    // Storage scanner channels.
    let (storage_tx, storage_rx) = channel();
    spawn_storage_scanner(storage_tx);
    let (dust_tx, dust_rx) = channel::<Option<PackageStorageCategory>>();
    let (dust_tree_tx, dust_tree_rx) = channel::<DustTreeMessage>();

    let mut storage_categories = vec![all_category()];
    let mut dust_dir_cache: HashMap<String, Vec<PackageStorageItem>> = HashMap::new();
    let mut dust_scanning_paths: HashSet<String> = HashSet::new();
    let mut is_dust_scanning = false;

    let mut last_tick = Instant::now();

    loop {
        let timeout = TICK_INTERVAL
            .checked_sub(last_tick.elapsed())
            .unwrap_or(Duration::ZERO)
            .min(Duration::from_millis(120));

        // Drain incoming commands from the UI thread.
        let mut force_publish = false;
        let mut force_refresh_procs = false;

        if let Ok(cmd) = cmd_rx.recv_timeout(timeout) {
            let mut pending = vec![cmd];
            while let Ok(more) = cmd_rx.try_recv() {
                pending.push(more);
            }
            for cmd in pending {
                match cmd {
                    GuiCommand::TogglePause => {
                        paused = !paused;
                        if !paused {
                            let target = snapshots.len().saturating_sub(1);
                            activate_snapshot(
                                &mut snapshots,
                                &mut snapshot_idx,
                                target,
                                sort_col,
                                sort_asc,
                            );
                            last_tick = Instant::now();
                        }
                        force_publish = true;
                    }
                    GuiCommand::TravelBack => {
                        paused = true;
                        let target = snapshot_idx.saturating_sub(1);
                        activate_snapshot(
                            &mut snapshots,
                            &mut snapshot_idx,
                            target,
                            sort_col,
                            sort_asc,
                        );
                        force_publish = true;
                    }
                    GuiCommand::TravelForward => {
                        paused = true;
                        if snapshot_idx + 1 < snapshots.len() {
                            let target = snapshot_idx + 1;
                            activate_snapshot(
                                &mut snapshots,
                                &mut snapshot_idx,
                                target,
                                sort_col,
                                sort_asc,
                            );
                        }
                        force_publish = true;
                    }
                    GuiCommand::JumpLive => {
                        paused = false;
                        let target = snapshots.len().saturating_sub(1);
                        activate_snapshot(
                            &mut snapshots,
                            &mut snapshot_idx,
                            target,
                            sort_col,
                            sort_asc,
                        );
                        last_tick = Instant::now();
                        force_publish = true;
                    }
                    GuiCommand::SetSort(col, asc) => {
                        sort_col = col;
                        sort_asc = asc;
                        sort_processes(&mut snapshots[snapshot_idx].processes, sort_col, sort_asc);
                        sort_processes(&mut live.processes, sort_col, sort_asc);
                        force_publish = true;
                    }
                    GuiCommand::SendSignal { targets, signal } => {
                        let mut err = None;
                        for target in &targets {
                            if let Err(msg) = validate_process_target(target) {
                                err = Some(msg);
                                break;
                            }
                        }
                        if let Some(msg) = err {
                            ui_handle.post(move || {
                                state.error_popup.set(Some(ProcessErrorPopup {
                                    title: "Process Validation Error".to_string(),
                                    message_lines: vec![
                                        msg,
                                        "Action cancelled to protect unintended processes."
                                            .to_string(),
                                    ],
                                }));
                            });
                        } else {
                            for target in &targets {
                                if let Some(pid) = rustix::process::Pid::from_raw(target.pid as i32)
                                {
                                    let _ = rustix::process::kill_process(pid, signal);
                                }
                            }
                            std::thread::sleep(KILL_SETTLE);
                            force_refresh_procs = true;
                        }
                    }
                    GuiCommand::ScanDustRoot => {
                        if !is_dust_scanning {
                            is_dust_scanning = true;
                            dust_dir_cache.clear();
                            dust_scanning_paths.clear();
                            let tx = dust_tx.clone();
                            std::thread::spawn(move || {
                                let _ = tx.send(read_dust_storage());
                            });
                            ui_handle.post(move || state.is_dust_scanning.set(true));
                        }
                    }
                    GuiCommand::ToggleDustDir { path, depth } => {
                        let changed = toggle_dust_directory(
                            &mut storage_categories,
                            &mut dust_dir_cache,
                            &mut dust_scanning_paths,
                            &dust_tree_tx,
                            &path,
                            depth,
                        );
                        if changed {
                            let cats = storage_categories.clone();
                            ui_handle.post(move || state.storage_categories.set(cats));
                        }
                    }
                }
            }
        }

        // Drain storage scanner results.
        let mut storage_changed = false;
        while let Ok(new_cats) = storage_rx.try_recv() {
            let all_entry = storage_categories
                .iter()
                .find(|c| c.name == "All")
                .cloned()
                .unwrap_or_else(all_category);
            let mut combined = vec![all_entry];
            combined.extend(new_cats);
            storage_categories = combined;
            storage_changed = true;
        }
        while let Ok(dust_res) = dust_rx.try_recv() {
            is_dust_scanning = false;
            if let Some(cat) = dust_res {
                match storage_categories.iter().position(|c| c.name == "All") {
                    Some(pos) => storage_categories[pos] = cat,
                    None => storage_categories.insert(0, cat),
                }
            }
            storage_changed = true;
            ui_handle.post(move || state.is_dust_scanning.set(false));
        }
        while let Ok((parent_path, children)) = dust_tree_rx.try_recv() {
            dust_scanning_paths.remove(&parent_path);
            dust_dir_cache.insert(parent_path.clone(), children.clone());
            if let Some(cat) = storage_categories.iter_mut().find(|c| c.name == "All")
                && let Some(idx) = cat.items.iter().position(|i| i.path == parent_path)
            {
                cat.items[idx].is_scanning = false;
                if !cat.items[idx].is_expanded {
                    cat.items[idx].is_expanded = true;
                    let insert_pos = idx + 1;
                    cat.items.splice(insert_pos..insert_pos, children);
                }
            }
            storage_changed = true;
        }
        if storage_changed {
            let cats = storage_categories.clone();
            ui_handle.post(move || state.storage_categories.set(cats));
        }

        // Immediate process list refresh after signalling a process.
        if force_refresh_procs {
            let now = Instant::now();
            let dt = now.duration_since(last_process_sample).as_secs_f64();
            live.processes = read_processes(&mut prev_procs, &users, dt);
            live.process_net_source = process_network.sample(&mut live.processes);
            last_process_sample = now;
            sort_processes(&mut live.processes, sort_col, sort_asc);
            if !paused {
                snapshots[snapshot_idx].processes = live.processes.clone();
            }
            force_publish = true;
        }

        // Regular periodic telemetry tick.
        if last_tick.elapsed() >= TICK_INTERVAL {
            let dt = last_tick.elapsed().as_secs_f64();

            live.sys_info = read_system_general_info();
            live.battery = read_battery();

            let now = Instant::now();
            let proc_dt = now.duration_since(last_process_sample).as_secs_f64();
            live.processes = read_processes(&mut prev_procs, &users, proc_dt);
            live.process_net_source = process_network.sample(&mut live.processes);
            last_process_sample = now;
            sort_processes(&mut live.processes, sort_col, sort_asc);

            std::mem::swap(&mut prev_ticks, &mut curr_ticks);
            read_cpu_ticks(&mut io_buf, &mut curr_ticks);
            live.mem = read_memory(&mut io_buf);

            let (g_usage, cores) = compute_cpu_usage(&prev_ticks, &curr_ticks);
            live.global_usage = g_usage;
            live.core_usages = cores;

            let (cur, min, max) = read_cpu_freq_info();
            live.cpu_cur_mhz = cur;
            live.cpu_min_mhz = min;
            live.cpu_max_mhz = max;
            live.cpu_temp = read_cpu_temp();
            live.ram_temp = read_ram_temp();
            live.ram_info = get_ram_info(live.mem.total_mem_mb, &cpu_model);

            live.gpu_metrics = read_gpu_metrics();
            live.net_ifaces = read_network_interfaces(&mut prev_net, dt);
            live.net_connections = read_network_connections(&dns_resolver);
            let primary_iface = live
                .net_ifaces
                .iter()
                .find(|i| i.operstate == "up")
                .or_else(|| live.net_ifaces.first());
            let rx_pct = primary_iface
                .map(|i| io_gradient_pct(i.rx_speed))
                .unwrap_or(0.0);
            let tx_pct = primary_iface
                .map(|i| io_gradient_pct(i.tx_speed))
                .unwrap_or(0.0);

            live.disk_mounts = read_disk_mounts();
            live.disk_io = read_disk_io(&mut prev_disk, dt);

            live.history.push(MetricSample {
                cpu: live.global_usage,
                mem: live.mem_used_pct(),
                swap: live.swap_used_pct(),
                gpu: live
                    .gpu_metrics
                    .utilization_available
                    .then_some(live.gpu_metrics.utilization_pct),
                gpu_vram: live.vram_used_pct(),
                net_rx: rx_pct,
                net_tx: tx_pct,
                disk_read: io_gradient_pct(live.disk_io.read_speed),
                disk_write: io_gradient_pct(live.disk_io.write_speed),
            });

            if !paused {
                snapshots[snapshot_idx].compact_history();
            }
            append_snapshot(
                &mut snapshots,
                &mut snapshot_idx,
                paused,
                live.historical_copy(),
            );
            if !paused {
                sort_processes(&mut snapshots[snapshot_idx].processes, sort_col, sort_asc);
            }

            last_tick = Instant::now();
            force_publish = true;
        }

        if force_publish {
            let active = Arc::new(snapshots[snapshot_idx].clone());
            let idx = snapshot_idx;
            let total = snapshots.len();
            let is_paused = paused;

            // Compute open process inspector details off the UI thread.
            let wanted_pid = inspected_pid.load(Ordering::Relaxed);
            let refreshed_detail = if wanted_pid != 0 {
                active.processes.iter().find(|p| p.pid == wanted_pid).map(|proc_info| {
                    let is_hist = idx + 1 < total;
                    let proc_map: HashMap<u32, &ProcessInfo> =
                        active.processes.iter().map(|p| (p.pid, p)).collect();
                    (wanted_pid, read_process_detail(proc_info, &proc_map, is_hist))
                })
            } else {
                None
            };

            ui_handle.post(move || {
                state.snapshot.set(active);
                state.snapshot_idx.set(idx);
                state.snapshot_total.set(total);
                state.paused.set(is_paused);

                if let Some((pid, detail)) = refreshed_detail
                    && state.proc_selected_pid.get_untracked() == Some(pid)
                {
                    state.proc_detail.set(Some(detail));
                }
            });
        }
    }
}

/// Computes overall and per-core CPU busy percentages from consecutive tick samples.
fn compute_cpu_usage(prev: &[CpuTicks], curr: &[CpuTicks]) -> (f64, Vec<f64>) {
    if prev.is_empty() || curr.is_empty() {
        return (0.0, Vec::new());
    }
    let global = calculate_usage(&prev[0], &curr[0]);
    let cores = (1..curr.len().min(prev.len()))
        .map(|i| calculate_usage(&prev[i], &curr[i]))
        .collect();
    (global, cores)
}

/// Switches the active snapshot index, compacting the previous frame and materializing the new one.
fn activate_snapshot(
    snapshots: &mut [Snapshot],
    snapshot_idx: &mut usize,
    target: usize,
    sort_col: ProcessSortColumn,
    sort_asc: bool,
) {
    if target != *snapshot_idx && target < snapshots.len() {
        snapshots[*snapshot_idx].compact_history();
        *snapshot_idx = target;
        snapshots[*snapshot_idx].materialize_history();
        sort_processes(&mut snapshots[*snapshot_idx].processes, sort_col, sort_asc);
    }
}

/// Appends a snapshot onto the bounded history ring while preserving the viewed index when paused.
fn append_snapshot(
    snapshots: &mut Vec<Snapshot>,
    snapshot_idx: &mut usize,
    paused: bool,
    mut snapshot: Snapshot,
) {
    if !paused {
        snapshot.materialize_history();
    }
    snapshots.push(snapshot);
    if snapshots.len() > MAX_SNAPSHOTS {
        snapshots.remove(0);
        if paused {
            *snapshot_idx = snapshot_idx.saturating_sub(1);
        }
    }
    if !paused {
        *snapshot_idx = snapshots.len().saturating_sub(1);
    }
}

/// Spawns the periodic background scanner for package/storage categories.
fn spawn_storage_scanner(tx: Sender<Vec<PackageStorageCategory>>) {
    std::thread::spawn(move || {
        loop {
            let categories = read_package_storage_categories();
            if tx.send(categories).is_err() {
                break;
            }
            std::thread::sleep(Duration::from_secs(60));
        }
    });
}

/// Expands or collapses a directory row inside the `"All"` storage category.
fn toggle_dust_directory(
    categories: &mut [PackageStorageCategory],
    cache: &mut HashMap<String, Vec<PackageStorageItem>>,
    in_flight: &mut HashSet<String>,
    tx: &Sender<DustTreeMessage>,
    path: &str,
    depth: usize,
) -> bool {
    let Some(cat) = categories.iter_mut().find(|c| c.name == "All") else {
        return false;
    };
    let Some(idx) = cat.items.iter().position(|i| i.path == path) else {
        return false;
    };
    if !cat.items[idx].is_dir {
        return false;
    }

    if cat.items[idx].is_expanded {
        cat.items[idx].is_expanded = false;
        let remove_start = idx + 1;
        let mut remove_end = remove_start;
        while remove_end < cat.items.len() && cat.items[remove_end].depth > depth {
            remove_end += 1;
        }
        cat.items.drain(remove_start..remove_end);
        true
    } else if let Some(children) = cache.get(path) {
        cat.items[idx].is_expanded = true;
        let insert_pos = idx + 1;
        cat.items.splice(insert_pos..insert_pos, children.clone());
        true
    } else if !in_flight.contains(path) {
        in_flight.insert(path.to_string());
        cat.items[idx].is_scanning = true;
        let path_owned = path.to_string();
        let tx_clone = tx.clone();
        std::thread::spawn(move || {
            let children = read_dust_path(&path_owned, depth);
            let _ = tx_clone.send((path_owned, children));
        });
        true
    } else {
        false
    }
}
