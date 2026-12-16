//! Minimal CLI argument handling and session bootstrap.

use std::process::ExitCode;

/// Parses CLI flags and launches the `bosh` shell wrapper on Linux.
pub fn run() -> ExitCode {
    let raw_argv0 = std::env::args().next().unwrap_or_default();
    let args: Vec<String> = std::env::args().skip(1).collect();

    if args.iter().any(|arg| arg == "--version" || arg == "-V") {
        println!("bosh {}", env!("CARGO_PKG_VERSION"));
        return ExitCode::SUCCESS;
    }

    let is_login =
        raw_argv0.starts_with('-') || args.iter().any(|arg| arg == "-l" || arg == "--login");

    #[cfg(target_os = "linux")]
    {
        crate::pty::launch_session(&args, is_login)
    }

    #[cfg(not(target_os = "linux"))]
    {
        let _ = is_login;
        eprintln!(
            "bosh runtime targets Linux VMs; core logic tests run everywhere via `cargo test`."
        );
        ExitCode::FAILURE
    }
}
