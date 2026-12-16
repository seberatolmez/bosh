//! Minimal ANSI line renderer, ghost suggestion formatting, and sanitization.

use crate::engine::ranker::SuggestionKind;

/// Strips ANSI escape sequences (CSI and BEL/ST-terminated OSC) and control
/// characters from untrusted text (such as filenames or history entries)
/// before rendering to the terminal.
#[must_use]
pub fn sanitize_display(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '\x1b' {
            match chars.peek().copied() {
                Some('[') => {
                    let _ = chars.next();
                    for seq_ch in chars.by_ref() {
                        if ('@'..='~').contains(&seq_ch) {
                            break;
                        }
                    }
                }
                Some(']') => {
                    let _ = chars.next();
                    let mut prev_esc = false;
                    for seq_ch in chars.by_ref() {
                        if seq_ch == '\x07' || (prev_esc && seq_ch == '\\') {
                            break;
                        }
                        prev_esc = seq_ch == '\x1b';
                    }
                }
                _ => {}
            }
            continue;
        }
        if !ch.is_control() {
            out.push(ch);
        }
    }
    out
}

/// Formats a sanitized plain-text preview label for inline ghost display.
#[must_use]
pub fn format_ghost_preview(kind: &SuggestionKind) -> String {
    match kind {
        SuggestionKind::HistorySuffix(suffix) => sanitize_display(suffix),
        SuggestionKind::TokenCompletion(completion) => {
            format!("  → {}", sanitize_display(completion))
        }
        SuggestionKind::TypoFix {
            replacement,
            destructive,
        } => {
            let safe = sanitize_display(replacement);
            if *destructive {
                format!("  ⚠ {safe}")
            } else {
                format!("  ↳ {safe}")
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_csi_osc_and_control_chars() {
        let dirty = "safe\x1b[2J_name\x1b]0;evil\x07_\x1b]7337;x\x1b\\ok\n\x08!";
        assert_eq!(sanitize_display(dirty), "safe_name_ok!");
    }

    #[test]
    fn formats_ghost_previews_safely() {
        assert_eq!(
            format_ghost_preview(&SuggestionKind::TypoFix {
                replacement: "./log\x1b[31m_old".to_string(),
                destructive: true,
            }),
            "  ⚠ ./log_old"
        );
        assert_eq!(
            format_ghost_preview(&SuggestionKind::TypoFix {
                replacement: "/opt/dspace9/repos/".to_string(),
                destructive: false,
            }),
            "  ↳ /opt/dspace9/repos/"
        );
    }
}
