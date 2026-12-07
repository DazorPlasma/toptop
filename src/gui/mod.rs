//! Native GPU-accelerated desktop GUI for `toptop`, built with `zgui`.
//!
//! Shares all Linux `/proc`, `sysfs`, GPU, network, and storage telemetry engines
//! with the terminal interface while rendering native Wayland/X11 windows via `wgpu`.

/// Hardware-accelerated vector charts and usage meters.
mod charts;
/// Reactive GUI state and background telemetry worker.
mod state;
/// Compile-time validated CSS stylesheet and dark design tokens.
mod style;
/// Individual dashboard tab views.
mod tabs;

use std::{cell::RefCell, rc::Rc};

use rustix::process::Signal as UnixSignal;
use zgui::prelude::*;
use zgui::reactive::RenderEffect;
use zgui::view::focus_is_text_entry;
#[allow(unused_imports)]
use zgui_ui::prelude::{ScrollArea, ScrollAreaProps};
#[allow(unused_imports)]
use zgui_ui_tokens::{ColorScheme, ThemeProvider, ThemeProviderProps};

#[allow(unused_imports)]
use crate::gui::{
    state::{GuiCommand, GuiState, GuiTab, TICK_INTERVAL},
    style::{SHEET, toptop_theme},
    tabs::{
        cpu_ram::{CpuRamTab, CpuRamTabProps},
        disks::{DisksTab, DisksTabProps},
        general::{GeneralTab, GeneralTabProps},
        gpu::{GpuTab, GpuTabProps},
        network::{NetworkTab, NetworkTabProps},
        processes::{ProcessesTab, ProcessesTabProps},
    },
};

/// Launches the `zgui` native desktop window for `toptop`.
///
/// # Errors
/// Returns a [`zgui::Error`] if window creation, font loading, or GPU initialization fails.
pub fn run() -> Result<(), zgui::Error> {
    app()
        .with_application_id("dev.dazorplasma.toptop")
        .with_title("toptop — System Monitor")
        .with_size(1280.0, 820.0)
        .with_stylesheet(SHEET)
        .run(|| view! { ToptopRoot() })
}

/// Root component hosting the theme provider, navigation bar, active tab, and modal overlays.
#[component]
fn ToptopRoot() -> impl IntoView {
    let state = GuiState::init();
    let active_tab = state.active_tab;
    let paused = state.paused;
    let snap_idx = state.snapshot_idx;
    let snap_total = state.snapshot_total;
    let kill_conf = state.kill_confirmation;
    let err_popup = state.error_popup;
    let shell_ref = NodeRef::new();
    let window_handle = try_use_window();

    // Window-wide capture keyboard listener mirroring all TUI keybindings while
    // respecting text entry focus in the Processes search Input.
    let held_key_listener: Rc<RefCell<Option<ListenerGuard>>> = Rc::new(RefCell::new(None));
    let key_watcher = {
        let held = Rc::clone(&held_key_listener);
        RenderEffect::new(move |_| {
            if shell_ref.get().is_none() || held.borrow().is_some() {
                return;
            }
            let Some(root) = shell_ref.window_root() else {
                return;
            };
            let win = window_handle.clone();
            *held.borrow_mut() = root.listen(
                events::KEY_DOWN,
                zgui::vocab::ListenerOptions::CAPTURE,
                move |ev: &mut EventCx<'_, events::KeyDown>| {
                    handle_global_key(ev, state, shell_ref, win.as_ref());
                },
            );
        })
    };
    on_cleanup_local(move || {
        drop(key_watcher);
        held_key_listener.borrow_mut().take();
    });

    view! {
        ThemeProvider(dark = toptop_theme(), scheme = ColorScheme::Dark) {
            column(
                node_ref = shell_ref,
                class = "app-shell",
                tabindex = Focus::Sequential,
            ) {
                // Top navigation & time-travel bar
                row(class = "topbar") {
                    row(class = "brand") {
                        text(class = "brand__title") {"toptop"}
                        text(class = "brand__version") {{concat!("v", env!("CARGO_PKG_VERSION"))}}
                    }

                    row(class = "nav-tabs") {
                        for item in move || GuiTab::ALL, key = |(tab, _, _): &(GuiTab, &str, &str)| *tab as u8 {
                            control(
                                class = "nav-tab",
                                class:active = move || active_tab.get() == item.0,
                                tabindex = Focus::Sequential,
                                on:click = move |_| active_tab.set(item.0),
                            ) {
                                text(class = "nav-tab__key") {{item.2}}
                                text {{item.1}}
                            }
                        }
                    }

                    spacer()

                    row(class = "time-controls") {
                        text(
                            class = "status-pill",
                            class:paused = move || paused.get(),
                        ) {
                            {move || {
                                let total = snap_total.get();
                                let idx = snap_idx.get();
                                let steps_back = total.saturating_sub(1 + idx);
                                if paused.get() {
                                    if steps_back > 0 {
                                        let secs = steps_back as u64 * TICK_INTERVAL.as_secs();
                                        format!("PAUSED -{secs}s ({}/{})", idx + 1, total)
                                    } else {
                                        format!("PAUSED ({}/{})", idx + 1, total)
                                    }
                                } else {
                                    format!("LIVE ({}/{})", idx + 1, total)
                                }
                            }}
                        }
                        control(
                            class = "icon-btn",
                            tabindex = Focus::Sequential,
                            a11y:label = "Previous snapshot",
                            on:click = move |_| state.send(GuiCommand::TravelBack),
                        ) {
                            "<"
                        }
                        control(
                            class = "icon-btn",
                            tabindex = Focus::Sequential,
                            a11y:label = "Pause or resume telemetry",
                            on:click = move |_| state.send(GuiCommand::TogglePause),
                        ) {
                            {move || if paused.get() { "Resume" } else { "Pause" }}
                        }
                        control(
                            class = "icon-btn",
                            tabindex = Focus::Sequential,
                            a11y:label = "Next snapshot",
                            on:click = move |_| state.send(GuiCommand::TravelForward),
                        ) {
                            ">"
                        }
                        if move || paused.get() {
                            control(
                                class = "icon-btn icon-btn--primary",
                                tabindex = Focus::Sequential,
                                on:click = move |_| state.send(GuiCommand::JumpLive),
                            ) {
                                "Live"
                            }
                        }
                    }
                }

                // Processes tab manages its own pinned header + virtualized scroll region.
                if move || active_tab.get() == GuiTab::Processes {
                    ProcessesTab(state = state)
                }

                // Other dashboard tabs live inside a shared scrollable region.
                if move || active_tab.get() != GuiTab::Processes {
                    ScrollArea(class = "main-scroll") {
                        if move || active_tab.get() == GuiTab::General {
                            GeneralTab(state = state)
                        }
                        if move || active_tab.get() == GuiTab::CpuRam {
                            CpuRamTab(state = state)
                        }
                        if move || active_tab.get() == GuiTab::Gpu {
                            GpuTab(state = state)
                        }
                        if move || active_tab.get() == GuiTab::Network {
                            NetworkTab(state = state)
                        }
                        if move || active_tab.get() == GuiTab::Disks {
                            DisksTab(state = state)
                        }
                    }
                }

                // Validation error modal overlay
                if move || err_popup.get().is_some() {
                    column(class = "modal-backdrop") {
                        column(class = "modal-card") {
                            text(class = "modal-title") {
                                {move || err_popup.get().map(|e| e.title).unwrap_or_default()}
                            }
                            column(class = "modal-body") {
                                text {
                                    {move || {
                                        err_popup
                                            .get()
                                            .map(|e| e.message_lines.join("\n"))
                                            .unwrap_or_default()
                                    }}
                                }
                            }
                            row(class = "modal-footer") {
                                control(
                                    class = "icon-btn icon-btn--primary",
                                    tabindex = Focus::Sequential,
                                    on:click = move |_| err_popup.set(None),
                                ) {
                                    "Dismiss"
                                }
                            }
                        }
                    }
                }

                // Process termination confirmation modal overlay
                if move || kill_conf.get().is_some() {
                    column(class = "modal-backdrop") {
                        column(class = "modal-card") {
                            text(class = "modal-title") {
                                {move || {
                                    kill_conf
                                        .get()
                                        .map(|c| {
                                            if c.is_kill {
                                                "Force Kill Process (SIGKILL)".to_string()
                                            } else {
                                                "Terminate Process (SIGTERM)".to_string()
                                            }
                                        })
                                        .unwrap_or_default()
                                }}
                            }
                            column(class = "modal-body") {
                                text {
                                    {move || {
                                        kill_conf
                                            .get()
                                            .map(|c| {
                                                let sig = if c.is_kill { "SIGKILL" } else { "SIGTERM" };
                                                let pid_list = c
                                                    .pids
                                                    .iter()
                                                    .take(8)
                                                    .map(u32::to_string)
                                                    .collect::<Vec<_>>()
                                                    .join(", ");
                                                let more = if c.pids.len() > 8 {
                                                    format!(" (+{} more)", c.pids.len() - 8)
                                                } else {
                                                    String::new()
                                                };
                                                format!(
                                                    "Send {sig} to '{}' ({} PID(s): {pid_list}{more})?",
                                                    c.process_name,
                                                    c.pids.len()
                                                )
                                            })
                                            .unwrap_or_default()
                                    }}
                                }
                            }
                            row(class = "modal-footer") {
                                control(
                                    class = "icon-btn",
                                    tabindex = Focus::Sequential,
                                    on:click = move |_| kill_conf.set(None),
                                ) {
                                    "Cancel"
                                }
                                control(
                                    class = "icon-btn icon-btn--danger",
                                    tabindex = Focus::Sequential,
                                    on:click = move |_| state.confirm_kill(),
                                ) {
                                    {move || {
                                        kill_conf
                                            .get()
                                            .map(|c| if c.is_kill { "Send SIGKILL" } else { "Send SIGTERM" })
                                            .unwrap_or("Confirm")
                                    }}
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// Processes window-wide keyboard shortcuts with full TUI parity.
fn handle_global_key(
    ev: &mut EventCx<'_, events::KeyDown>,
    state: GuiState,
    shell_ref: NodeRef,
    window: Option<&WindowHandle>,
) {
    let consume = |ev: &mut EventCx<'_, events::KeyDown>| {
        ev.prevent_default();
        ev.stop_propagation();
    };

    // 1. Blocking modal dialogs capture keys first.
    if state.error_popup.get_untracked().is_some() {
        state.error_popup.set(None);
        consume(ev);
        return;
    }
    if state.kill_confirmation.get_untracked().is_some() {
        match &ev.key {
            Key::Named(NamedKey::Enter) => {
                state.confirm_kill();
                consume(ev);
            }
            Key::Character(s) if s.eq_ignore_ascii_case("y") => {
                state.confirm_kill();
                consume(ev);
            }
            Key::Named(NamedKey::Escape) => {
                state.kill_confirmation.set(None);
                consume(ev);
            }
            Key::Character(s) if s.eq_ignore_ascii_case("n") => {
                state.kill_confirmation.set(None);
                consume(ev);
            }
            _ => {}
        }
        return;
    }

    // 2. When a text input (Processes search box) has focus, let typing through;
    // Escape clears search and blurs, Enter keeps query and blurs.
    if focus_is_text_entry() {
        match &ev.key {
            Key::Named(NamedKey::Escape) => {
                state.proc_query.set(String::new());
                shell_ref.focus();
                consume(ev);
            }
            Key::Named(NamedKey::Enter) => {
                shell_ref.focus();
                consume(ev);
            }
            _ => {}
        }
        return;
    }

    // 3. Ctrl+C quits immediately (matching TUI).
    if ev.modifiers.control() && matches!(&ev.key, Key::Character(s) if s.eq_ignore_ascii_case("c"))
    {
        if let Some(win) = window {
            win.close();
        }
        consume(ev);
        return;
    }

    // Ignore shortcuts when Ctrl/Alt/Meta modifiers are held (except Shift for BackTab / G / R).
    if ev.modifiers.control() || ev.modifiers.alt() || ev.modifiers.meta() {
        return;
    }

    let tab = state.active_tab.get_untracked();

    // While Process Inspector is open, `q` closes the inspector instead of quitting (matching TUI).
    if tab == GuiTab::Processes
        && state.proc_show_detail.get_untracked()
        && matches!(&ev.key, Key::Character(s) if s.eq_ignore_ascii_case("q"))
    {
        state.proc_show_detail.set(false);
        consume(ev);
        return;
    }

    // 4. Global navigation, time-travel, pause, and quit shortcuts.
    match &ev.key {
        Key::Character(s) if s == "q" => {
            if let Some(win) = window {
                win.close();
            }
            consume(ev);
            return;
        }
        Key::Named(NamedKey::Tab) => {
            let next = if ev.modifiers.shift() {
                tab.prev()
            } else {
                tab.next()
            };
            state.active_tab.set(next);
            consume(ev);
            return;
        }
        Key::Character(s) if s == "1" => {
            state.active_tab.set(GuiTab::General);
            consume(ev);
            return;
        }
        Key::Character(s) if s == "2" => {
            state.active_tab.set(GuiTab::Processes);
            consume(ev);
            return;
        }
        Key::Character(s) if s == "3" => {
            state.active_tab.set(GuiTab::CpuRam);
            consume(ev);
            return;
        }
        Key::Character(s) if s == "4" => {
            state.active_tab.set(GuiTab::Gpu);
            consume(ev);
            return;
        }
        Key::Character(s) if s == "5" => {
            state.active_tab.set(GuiTab::Network);
            consume(ev);
            return;
        }
        Key::Character(s) if s == "6" => {
            state.active_tab.set(GuiTab::Disks);
            consume(ev);
            return;
        }
        Key::Character(s) if s == "[" => {
            state.send(GuiCommand::TravelBack);
            consume(ev);
            return;
        }
        Key::Character(s) if s == "]" => {
            state.send(GuiCommand::TravelForward);
            consume(ev);
            return;
        }
        Key::Named(NamedKey::Space) => {
            state.send(GuiCommand::TogglePause);
            consume(ev);
            return;
        }
        Key::Named(NamedKey::Escape) => {
            if state.proc_show_detail.get_untracked() {
                state.proc_show_detail.set(false);
            } else if !state.proc_query.get_untracked().is_empty() && tab == GuiTab::Processes {
                state.proc_query.set(String::new());
            } else if state.proc_selected_pid.get_untracked().is_some()
                || state.proc_selected_group.get_untracked().is_some()
            {
                state.clear_process_selection();
            }
            consume(ev);
            return;
        }
        _ => {}
    }

    // 5. Tab-specific shortcuts.
    match tab {
        GuiTab::General => {
            if matches!(&ev.key, Key::Character(s) if s == "c" || s == "y") {
                state.copy_overview();
                consume(ev);
            }
        }
        GuiTab::Processes => match &ev.key {
            Key::Character(s) if s == "/" => {
                state.proc_query.set(String::new());
                state.proc_search_ref.focus();
                consume(ev);
            }
            Key::Character(s) if s == "a" => {
                state.toggle_advanced_processes();
                consume(ev);
            }
            Key::Character(s) if s == "r" => {
                state.reverse_sort();
                consume(ev);
            }
            Key::Named(NamedKey::ArrowLeft) => {
                state.cycle_sort_column(-1);
                consume(ev);
            }
            Key::Named(NamedKey::ArrowRight) => {
                state.cycle_sort_column(1);
                consume(ev);
            }
            Key::Named(NamedKey::ArrowDown) => {
                state.move_process_selection(1);
                consume(ev);
            }
            Key::Character(s) if s == "j" => {
                state.move_process_selection(1);
                consume(ev);
            }
            Key::Named(NamedKey::ArrowUp) => {
                state.move_process_selection(-1);
                consume(ev);
            }
            Key::Character(s) if s == "k" => {
                state.move_process_selection(-1);
                consume(ev);
            }
            Key::Named(NamedKey::PageDown) => {
                state.move_process_selection(10);
                consume(ev);
            }
            Key::Named(NamedKey::PageUp) => {
                state.move_process_selection(-10);
                consume(ev);
            }
            Key::Named(NamedKey::Home) => {
                state.select_process_edge(false);
                consume(ev);
            }
            Key::Character(s) if s == "g" => {
                state.select_process_edge(false);
                consume(ev);
            }
            Key::Named(NamedKey::End) => {
                state.select_process_edge(true);
                consume(ev);
            }
            Key::Character(s) if s == "G" => {
                state.select_process_edge(true);
                consume(ev);
            }
            Key::Named(NamedKey::Enter) => {
                state.activate_selected_process();
                consume(ev);
            }
            Key::Character(s) if s.eq_ignore_ascii_case("c") => {
                state.signal_selected_process(UnixSignal::TERM, false);
                consume(ev);
            }
            Key::Character(s) if s.eq_ignore_ascii_case("t") => {
                state.signal_selected_process(UnixSignal::KILL, true);
                consume(ev);
            }
            _ => {}
        },
        GuiTab::Disks => match &ev.key {
            Key::Named(NamedKey::ArrowLeft) => {
                state.cycle_storage_category(-1);
                consume(ev);
            }
            Key::Character(s) if s == "h" => {
                state.cycle_storage_category(-1);
                consume(ev);
            }
            Key::Named(NamedKey::ArrowRight) => {
                state.cycle_storage_category(1);
                consume(ev);
            }
            Key::Character(s) if s == "l" => {
                state.cycle_storage_category(1);
                consume(ev);
            }
            Key::Character(s) if s == "." => {
                state.disk_show_hidden.update(|v| *v = !*v);
                consume(ev);
            }
            Key::Character(s) if s.eq_ignore_ascii_case("r") => {
                state.send(GuiCommand::ScanDustRoot);
                consume(ev);
            }
            _ => {}
        },
        GuiTab::CpuRam | GuiTab::Gpu | GuiTab::Network => {}
    }
}
