#![forbid(unsafe_code)]
#![deny(missing_docs)]
#![deny(clippy::missing_docs_in_private_items)]

//! # toptop
//!
//! A fast, memory-efficient, real-time Linux system monitor and resource visualizer
//! with both a terminal interface (Ratatui) and a native GPU-accelerated desktop GUI (`zgui`).

/// Application state, event loop, and input handling for the terminal interface.
pub mod app;
/// Native GPU-accelerated desktop graphical interface powered by `zgui`.
#[cfg(feature = "gui")]
pub mod gui;
/// Process telemetry and table sorting module.
pub mod process;
/// Per-process TCP diagnostics and privileged packet-capture sampling.
pub mod process_network;
/// Point-in-time telemetry snapshots and history buffers.
pub mod snapshot;
/// System telemetry and hardware probe module.
pub mod system;
/// Theme, multi-stop linear gradient, and color calculation module.
pub mod theme;
/// Terminal user interface layout and Ratatui rendering engine.
pub mod ui;
/// Formatter utilities, fuzzy searching, and clipboard helpers.
pub mod utils;

use std::io;

use crossterm::{
    ExecutableCommand,
    event::{DisableMouseCapture, EnableMouseCapture},
    terminal::{EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode},
};
use ratatui::{Terminal, backend::CrosstermBackend};

use crate::app::App;

/// Runs the terminal interface (`toptop` TUI).
///
/// Initializes terminal raw mode, sets up panic hooks to restore the terminal cleanly,
/// executes the Ratatui event loop, and restores terminal state on exit.
///
/// # Errors
/// Returns an `io::Result` if terminal initialization, rendering, or restoration fails.
pub fn run_tui() -> io::Result<()> {
    enable_raw_mode()?;
    io::stdout()
        .execute(EnterAlternateScreen)?
        .execute(EnableMouseCapture)?;

    let original_panic = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let _ = disable_raw_mode();
        let _ = io::stdout().execute(DisableMouseCapture);
        let _ = io::stdout().execute(LeaveAlternateScreen);
        original_panic(info);
    }));

    let mut terminal = Terminal::new(CrosstermBackend::new(io::stdout()))?;
    let result = App::new().run(&mut terminal);

    disable_raw_mode()?;
    io::stdout()
        .execute(DisableMouseCapture)?
        .execute(LeaveAlternateScreen)?;

    result
}
