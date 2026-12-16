//! Command role classification, wrapper handling, and destructive-command markers.

/// Expected role of a path argument for a given command.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArgRole {
    /// Expects an existing directory (e.g. `cd`, `pushd`, `tree`, `rmdir`).
    ExistingDir,
    /// Expects an existing file or directory (e.g. `cat`, `grep`, `rm`).
    ExistingPath,
    /// May open an existing file or create a new one (e.g. `nano`, `vim`).
    EditTarget,
    /// Sources must exist; final destination may be new or an existing directory (`cp`, `mv`).
    CopyMove,
    /// Expects an executable file or directory in command position (e.g. `./script.sh`).
    Executable,
    /// Final segment is expected to be new; only parent directories may be corrected (`mkdir`, `touch`).
    NewTarget,
    /// Remote or opaque argument; do not touch against local filesystem.
    RemoteOrOpaque,
    /// Unlisted command (e.g. `git`, `systemctl`); only resolve explicit path tokens.
    Unknown,
}

/// Role and safety metadata for a resolved command invocation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CommandSpec {
    /// Expected argument role.
    pub role: ArgRole,
    /// Whether the command is potentially destructive (`rm`, `mv`, `dd`, `kill`, etc.).
    pub destructive: bool,
}

/// Classifies a command name without subcommand context.
#[must_use]
pub fn classify_command(command: &str) -> (ArgRole, bool) {
    let spec = classify_command_with_args(command, &[]);
    (spec.role, spec.destructive)
}

/// Classifies a command invocation using already-typed preceding arguments
/// (e.g. to detect `docker exec`, `podman exec`, `kubectl exec`).
#[must_use]
pub fn classify_command_with_args(command: &str, preceding_args: &[&str]) -> CommandSpec {
    let destructive = is_destructive_command(command);
    let role = match command {
        "cd" | "pushd" | "tree" | "rmdir" => ArgRole::ExistingDir,
        "nano" | "vim" | "vi" | "nvim" => ArgRole::EditTarget,
        "cp" | "mv" | "ln" | "rsync" => ArgRole::CopyMove,
        "mkdir" | "touch" => ArgRole::NewTarget,
        "ssh" | "scp" | "sftp" => ArgRole::RemoteOrOpaque,
        "docker" | "podman" | "kubectl" => {
            if preceding_args
                .iter()
                .any(|arg| *arg == "exec" || *arg == "cp")
            {
                ArgRole::RemoteOrOpaque
            } else {
                ArgRole::Unknown
            }
        }
        "cat" | "less" | "more" | "head" | "tail" | "grep" | "rg" | "awk" | "sed" | "rm"
        | "chmod" | "chown" | "stat" | "ls" | "du" | "tar" | "diff" | "find" | "wc" | "sort"
        | "uniq" | "file" | "source" | "." => ArgRole::ExistingPath,
        _ => ArgRole::Unknown,
    };
    CommandSpec { role, destructive }
}

/// Returns `true` if `command` is classified as destructive (`⚠`).
#[must_use]
pub fn is_destructive_command(command: &str) -> bool {
    matches!(
        command,
        "rm" | "rmdir"
            | "mv"
            | "dd"
            | "kill"
            | "killall"
            | "pkill"
            | "chmod"
            | "chown"
            | "truncate"
            | "shutdown"
            | "reboot"
    )
}

/// Returns `true` if `command` is a prefix wrapper that shifts the real command position.
#[must_use]
pub fn is_wrapper_command(command: &str) -> bool {
    matches!(
        command,
        "sudo" | "env" | "time" | "watch" | "nohup" | "xargs"
    )
}

/// Returns `true` if a flag on `wrapper` consumes the immediately following token as its value.
#[must_use]
pub fn wrapper_flag_takes_value(wrapper: &str, flag: &str) -> bool {
    match wrapper {
        "sudo" => matches!(
            flag,
            "-u" | "-g" | "-C" | "-D" | "-h" | "-p" | "-r" | "-t" | "-U"
        ),
        "env" => matches!(flag, "-u" | "-C" | "-S" | "--unset" | "--chdir"),
        "watch" => matches!(flag, "-n" | "-d" | "--interval" | "--differences"),
        "xargs" => matches!(flag, "-I" | "-n" | "-P" | "-L" | "-d" | "-a" | "-E" | "-s"),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_core_commands_and_destructive_flags() {
        assert_eq!(classify_command("cd"), (ArgRole::ExistingDir, false));
        assert_eq!(classify_command("rmdir"), (ArgRole::ExistingDir, true));
        assert_eq!(classify_command("rm"), (ArgRole::ExistingPath, true));
        assert_eq!(classify_command("cat"), (ArgRole::ExistingPath, false));
        assert_eq!(classify_command("nano"), (ArgRole::EditTarget, false));
        assert_eq!(classify_command("mv"), (ArgRole::CopyMove, true));
        assert_eq!(classify_command("cp"), (ArgRole::CopyMove, false));
        assert_eq!(classify_command("mkdir"), (ArgRole::NewTarget, false));
        assert_eq!(classify_command("ssh"), (ArgRole::RemoteOrOpaque, false));
        assert_eq!(classify_command("git"), (ArgRole::Unknown, false));
        assert!(is_destructive_command("kill"));
        assert!(is_destructive_command("dd"));
    }

    #[test]
    fn classifies_container_exec_as_remote() {
        let docker_exec = classify_command_with_args("docker", &["exec", "-it", "api"]);
        assert_eq!(docker_exec.role, ArgRole::RemoteOrOpaque);

        let kubectl_exec = classify_command_with_args("kubectl", &["exec", "pod-1", "--"]);
        assert_eq!(kubectl_exec.role, ArgRole::RemoteOrOpaque);

        let docker_build = classify_command_with_args("docker", &["build"]);
        assert_eq!(docker_build.role, ArgRole::Unknown);
    }
}
