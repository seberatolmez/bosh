//! Minimal ANSI line renderer, ghost suggestion formatting, and sanitization.

/// Strips ANSI escape sequences and ASCII control characters from untrusted
/// text (such as filenames or history entries) before rendering to the terminal.
#[must_use]
pub fn sanitize_display(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '\x1b' {
            if matches!(chars.peek(), Some('[' | ']')) {
                let is_osc = matches!(chars.peek(), Some(']'));
                let _ = chars.next();
                for seq_ch in chars.by_ref() {
                    if is_osc {
                        if seq_ch == '\x07' {
                            break;
                        }
                    } else if ('@'..='~').contains(&seq_ch) {
                        break;
                    }
                }
            }
            continue;
        }
        if !ch.is_control() {
            out.push(ch);
        }
    }
    out
}
