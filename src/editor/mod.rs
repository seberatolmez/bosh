//! Local prompt line editor, keymap, and Bash yield handoff logic.

pub mod buffer;
pub mod render;

/// Key actions processed while the wrapper is in `PROMPT` mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditorAction {
    /// Stay in `PROMPT` mode and redraw the line and optional ghost suggestion.
    Continue,
    /// Submit the finalized line to Bash via bracketed paste (`SUBMITTING`).
    Submit,
    /// Hand the current buffer and cursor position over to Bash (`PASSTHROUGH`).
    YieldToBash,
}
