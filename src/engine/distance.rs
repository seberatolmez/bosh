//! Weighted Damerau-Levenshtein scoring with QWERTY proximity, Turkish-ASCII
//! folding, and strict digit-difference rejection.

/// Evaluates whether a candidate string differs only by digits (which must
/// never be auto-corrected as a typo, e.g. `dspace7` vs `dspace9`).
#[must_use]
pub fn has_digit_mismatch(query: &str, candidate: &str) -> bool {
    let q_digits: String = query.chars().filter(char::is_ascii_digit).collect();
    let c_digits: String = candidate.chars().filter(char::is_ascii_digit).collect();
    !q_digits.is_empty() && q_digits != c_digits && !c_digits.starts_with(&q_digits)
}
