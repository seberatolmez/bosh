//! Entry point for the `bosh` shell wrapper binary.

use std::process::ExitCode;

fn main() -> ExitCode {
    bosh::cli::run()
}
