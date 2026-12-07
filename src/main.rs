#![forbid(unsafe_code)]
#![deny(missing_docs)]
#![deny(clippy::missing_docs_in_private_items)]

//! Entry point for the `toptop` binary.
//!
//! Launches the Ratatui terminal interface by default, or the native `zgui`
//! desktop interface when invoked with `--gui` / `-g`.

/// Global memory allocator using `dlmalloc` for TUI-only builds to minimize heap metadata overhead.
#[cfg(not(feature = "gui"))]
#[global_allocator]
static ALLOCATOR: dlmalloc::GlobalDlmalloc = dlmalloc::GlobalDlmalloc;

use std::io;

/// Prints command-line usage information to stdout.
fn print_help() {
    println!(
        "toptop {}\n\n\
         USAGE:\n\
           toptop [OPTIONS]\n\n\
         OPTIONS:\n\
           -g, --gui      Launch the native desktop GUI (powered by zgui)\n\
           -h, --help     Print this help message\n\
           -V, --version  Print version information",
        env!("CARGO_PKG_VERSION")
    );
}

/// Entry point for `toptop`.
///
/// # Errors
/// Returns an `io::Result` if launching the selected interface fails.
fn main() -> io::Result<()> {
    let mut launch_gui = false;
    for arg in std::env::args().skip(1) {
        match arg.as_str() {
            "-g" | "--gui" => launch_gui = true,
            "-h" | "--help" => {
                print_help();
                return Ok(());
            }
            "-V" | "--version" => {
                println!("toptop {}", env!("CARGO_PKG_VERSION"));
                return Ok(());
            }
            other => {
                eprintln!("Unknown option: {other}\nRun `toptop --help` for usage.");
                std::process::exit(2);
            }
        }
    }

    if launch_gui {
        #[cfg(feature = "gui")]
        {
            toptop::gui::run().map_err(|err| io::Error::other(err.to_string()))
        }
        #[cfg(not(feature = "gui"))]
        {
            Err(io::Error::other(
                "toptop was compiled without the `gui` feature; rebuild with `--features gui`",
            ))
        }
    } else {
        toptop::run_tui()
    }
}
