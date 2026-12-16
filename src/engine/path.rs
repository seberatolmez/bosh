//! Mid-path beam search resolver (`K = 3`) with safe shell quoting.

/// Beam width per path segment.
pub const DEFAULT_BEAM_WIDTH: usize = 3;

/// Safely quotes a shell argument when it contains whitespace or shell
/// metacharacters (`$`, `;`, `!`, `*`, quotes, etc.).
#[must_use]
pub fn shell_quote_if_needed(value: &str) -> String {
    let needs_quote = value.is_empty()
        || value.chars().any(|ch| {
            ch.is_whitespace()
                || matches!(
                    ch,
                    '$' | ';'
                        | '&'
                        | '|'
                        | '!'
                        | '*'
                        | '?'
                        | '['
                        | ']'
                        | '('
                        | ')'
                        | '{'
                        | '}'
                        | '<'
                        | '>'
                        | '\''
                        | '"'
                        | '\\'
                        | '`'
                )
        });

    if !needs_quote {
        return value.to_string();
    }

    let mut quoted = String::with_capacity(value.len() + 2);
    quoted.push('\'');
    for ch in value.chars() {
        if ch == '\'' {
            quoted.push_str("'\\''");
        } else {
            quoted.push(ch);
        }
    }
    quoted.push('\'');
    quoted
}
