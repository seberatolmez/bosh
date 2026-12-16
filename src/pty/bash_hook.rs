//! In-memory (`memfd`) Bash initialization hook generator.
//!
//! Explicitly sources `/etc/bash.bashrc` and `~/.bashrc` (plus login profile
//! files when invoked as a login shell), chains `PROMPT_COMMAND`/`PS0`/`PS2`
//! with a session-unique OSC 7337 nonce, enables bracketed paste, and detects
//! unsupported Bash versions (`< 4.4`).

use std::fmt::Write as _;
use std::fs::File;
use std::io::{self, Read as _};

/// Minimum Bash major/minor version required for full `PS0` + Readline 7 support.
pub const MIN_BASH_VERSION: (u32, u32) = (4, 4);

/// Generates a 64-bit (16 hex char) session-unique random nonce from `/dev/urandom`.
///
/// # Errors
/// Returns an `io::Error` if `/dev/urandom` cannot be opened or read.
pub fn generate_nonce() -> io::Result<String> {
    let mut file = File::open("/dev/urandom")?;
    let mut buf = [0_u8; 8];
    file.read_exact(&mut buf)?;
    let mut out = String::with_capacity(16);
    for byte in buf {
        let _ = write!(out, "{byte:02x}");
    }
    Ok(out)
}

/// Builds the in-memory Bash initialization script passed via `--rcfile`.
#[must_use]
pub fn generate_rcfile(nonce: &str, is_login: bool) -> String {
    let preamble = if is_login {
        r#"# bosh login shell initialization
if [ -r /etc/profile ]; then
    . /etc/profile
fi
if [ -r "$HOME/.bash_profile" ]; then
    . "$HOME/.bash_profile"
elif [ -r "$HOME/.bash_login" ]; then
    . "$HOME/.bash_login"
elif [ -r "$HOME/.profile" ]; then
    . "$HOME/.profile"
fi
"#
    } else {
        r#"# bosh interactive shell initialization
if [ -r /etc/bash.bashrc ]; then
    . /etc/bash.bashrc
fi
if [ -r "$HOME/.bashrc" ]; then
    . "$HOME/.bashrc"
fi
"#
    };

    format!(
        r#"{preamble}
if [ "${{BASH_VERSINFO[0]:-0}}" -lt {min_maj} ] || {{ [ "${{BASH_VERSINFO[0]:-0}}" -eq {min_maj} ] && [ "${{BASH_VERSINFO[1]:-0}}" -lt {min_min} ]; }}; then
    printf '\033]7337;bosh;{nonce};unsupported_bash;%s\007' "${{BASH_VERSION:-unknown}}"
    return 0 2>/dev/null || true
fi

bind 'set enable-bracketed-paste on' 2>/dev/null || true

__bosh_nonce='{nonce}'
__bosh_ps1_start_tag='\[\e]7337;bosh;{nonce};ps1_start\a\]'
__bosh_ready_tag='\[\e]7337;bosh;{nonce};prompt_ready\a\]'
__bosh_ps2_tag='\[\e]7337;bosh;{nonce};ps2\a\]'

__bosh_prompt_cmd() {{
    printf '\033]7337;bosh;%s;prompt_start\007' "$__bosh_nonce"
    case "${{PS1:-}}" in
        *";$__bosh_nonce;prompt_ready"*) ;;
        *) PS1="$__bosh_ps1_start_tag${{PS1:-}}$__bosh_ready_tag" ;;
    esac
    case "${{PS2:-}}" in
        *";$__bosh_nonce;ps2"*) ;;
        *) PS2="$__bosh_ps2_tag${{PS2:-> }}" ;;
    esac
}}

PS0=$'\e]7337;bosh;{nonce};cmd_start\a'"${{PS0:-}}"

if [[ "$(declare -p PROMPT_COMMAND 2>/dev/null)" == "declare -a"* ]]; then
    PROMPT_COMMAND=(__bosh_prompt_cmd "${{PROMPT_COMMAND[@]}}")
elif [ -n "${{PROMPT_COMMAND:-}}" ]; then
    PROMPT_COMMAND=$'__bosh_prompt_cmd\n'"$PROMPT_COMMAND"
else
    PROMPT_COMMAND='__bosh_prompt_cmd'
fi
"#,
        min_maj = MIN_BASH_VERSION.0,
        min_min = MIN_BASH_VERSION.1,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generates_16_char_hex_nonce() {
        let Ok(nonce) = generate_nonce() else {
            return;
        };
        assert_eq!(nonce.len(), 16);
        assert!(nonce.chars().all(|c| c.is_ascii_hexdigit()));
    }

    #[test]
    fn rcfile_contains_expected_hooks_and_mode_sources() {
        let non_login = generate_rcfile("abc123", false);
        assert!(non_login.contains(". \"$HOME/.bashrc\""));
        assert!(!non_login.contains("/etc/profile"));
        assert!(non_login.contains("7337;bosh;abc123;cmd_start"));
        assert!(non_login.contains("prompt_ready"));
        assert!(non_login.contains("enable-bracketed-paste on"));

        let login = generate_rcfile("abc123", true);
        assert!(login.contains("/etc/profile"));
        assert!(login.contains(".bash_profile"));
    }
}
