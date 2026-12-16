//! Command role classification and destructive-command safety markers.

/// Expected role of a path argument for a given command.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArgRole {
    /// Expects an existing directory (e.g. `cd`, `pushd`, `tree`).
    ExistingDir,
    /// Expects an existing file or directory (e.g. `cat`, `grep`, `rm`).
    ExistingPath,
    /// May open an existing file or create a new one (e.g. `nano`, `vim`).
    EditTarget,
    /// Sources must exist; final destination may be new or an existing directory (`cp`, `mv`).
    CopyMove,
    /// Final segment is expected to be new; only parent directories may be corrected (`mkdir`, `touch`).
    NewTarget,
    /// Remote or opaque argument; do not touch against local filesystem.
    RemoteOrOpaque,
}

/// Returns the argument role and whether the command is marked destructive.
#[must_use]
#[allow(clippy::match_same_arms)]
pub fn classify_command(command: &str) -> (ArgRole, bool) {
    match command {
        "cd" | "pushd" | "tree" | "rmdir" => (ArgRole::ExistingDir, command == "rmdir"),
        "nano" | "vim" | "vi" | "nvim" => (ArgRole::EditTarget, false),
        "cp" | "mv" | "ln" | "rsync" => (ArgRole::CopyMove, command == "mv"),
        "mkdir" | "touch" => (ArgRole::NewTarget, false),
        "ssh" | "scp" => (ArgRole::RemoteOrOpaque, false),
        "rm" | "dd" | "chmod" | "chown" | "truncate" => (ArgRole::ExistingPath, true),
        "cat" | "less" | "more" | "head" | "tail" | "grep" | "rg" | "awk" | "sed" | "stat"
        | "ls" | "du" | "tar" | "diff" => (ArgRole::ExistingPath, false),
        _ => (ArgRole::EditTarget, false),
    }
}
