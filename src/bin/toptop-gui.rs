#![forbid(unsafe_code)]
#![deny(missing_docs)]
#![deny(clippy::missing_docs_in_private_items)]

//! Standalone launcher for the `toptop-gui` native desktop system monitor.

/// Launches the `zgui` desktop interface for `toptop`.
///
/// # Errors
/// Returns a [`zgui::Error`] if window creation or GPU initialization fails.
fn main() -> Result<(), zgui::Error> {
    toptop::gui::run()
}
