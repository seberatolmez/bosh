//! Minimal CLI argument handling and session bootstrap.

use std::process::ExitCode;

/// Parses CLI flags and launches the `bosh` shell wrapper or subcommand.
pub fn run() -> ExitCode {
    let raw_argv0 = std::env::args().next().unwrap_or_default();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let has_dash_c = args.iter().any(|arg| arg == "-c");

    if args.first().map(String::as_str) == Some("uninstall") {
        return crate::uninstall::run_cli(args.get(1..).unwrap_or(&[]));
    }

    if !has_dash_c && args.iter().any(|arg| arg == "--version" || arg == "-V") {
        println!("bosh {}", env!("CARGO_PKG_VERSION"));
        return ExitCode::SUCCESS;
    }

    if !has_dash_c && matches!(args.first().map(String::as_str), Some("--help" | "-h")) {
        print_help();
        return ExitCode::SUCCESS;
    }

    let is_login =
        raw_argv0.starts_with('-') || args.iter().any(|arg| arg == "-l" || arg == "--login");

    #[cfg(unix)]
    {
        crate::pty::launch_session(&args, is_login)
    }

    #[cfg(not(unix))]
    {
        let _ = is_login;
        eprintln!(
            "bosh runtime targets Linux and macOS; core logic tests run everywhere via `cargo test`."
        );
        ExitCode::FAILURE
    }
}

fn print_help() {
    println!(
        "bosh {} — typo-tolerant live ghost-suggestion wrapper for GNU Bash 4.4+\n\n\
         Usage:\n  \
           bosh [-l|--login]              Start an interactive wrapped Bash session\n  \
           bosh -c <COMMAND> [...]        Pass through directly to Bash\n  \
           bosh uninstall [OPTIONS]       Remove the bosh binary and shell hooks\n  \
           bosh --version | -V            Print version and exit\n  \
           bosh --help | -h               Show this help message",
        env!("CARGO_PKG_VERSION")
    );
}
