//! Weighted Damerau-Levenshtein scoring with QWERTY proximity, Turkish-ASCII
//! folding, and strict digit-difference rejection.

const INF: f64 = 1_000_000.0;

/// Evaluates whether a candidate string differs by digits (which must
/// never be auto-corrected as a typo, e.g. `dspace7` vs `dspace9`).
#[must_use]
pub fn has_digit_mismatch(query: &str, candidate: &str) -> bool {
    let q_digits: String = query.chars().filter(char::is_ascii_digit).collect();
    let c_digits: String = candidate.chars().filter(char::is_ascii_digit).collect();
    !q_digits.is_empty() && q_digits != c_digits && !c_digits.starts_with(&q_digits)
}

/// Computes the weighted typo/match distance between `query` and `candidate`.
///
/// Lower scores represent better matches (`0.0` = exact, `0.1` = prefix).
/// Returns `None` if `query` is empty, digits conflict, or the weighted edit
/// cost exceeds the adaptive false-positive threshold.
#[must_use]
pub fn score(query: &str, candidate: &str) -> Option<f64> {
    if query.is_empty() {
        return None;
    }
    if query == candidate {
        return Some(0.0);
    }
    if candidate.starts_with(query) {
        return Some(0.1);
    }
    if has_digit_mismatch(query, candidate) {
        return None;
    }

    let q_chars: Vec<char> = query.chars().collect();
    let c_chars: Vec<char> = candidate.chars().collect();
    let q_len = q_chars.len();
    let c_len = c_chars.len();
    let threshold = adaptive_threshold(q_len);

    // Check case/Turkish-folded prefix match (e.g. `Sisli` -> `şişli`).
    let mut best: Option<f64> = folded_prefix_cost(&q_chars, &c_chars);

    // Check subsequence match (`reps` -> `repos`), ensuring no stray digits are skipped.
    if q_len >= 2 {
        if let Some(sub_cost) = subsequence_cost(&q_chars, &c_chars) {
            best = Some(best.map_or(sub_cost, |cur| cur.min(sub_cost)));
        }
    }

    // Weighted Damerau-Levenshtein (optimal string alignment with digit protection;
    // require >= 2 chars to avoid 1-char false positives like `.` -> `w`).
    if q_len >= 2 {
        if let Some(dl_cost) = weighted_damerau_levenshtein(&q_chars, &c_chars, threshold) {
            best = Some(best.map_or(dl_cost, |cur| cur.min(dl_cost)));
        }
    }

    let _ = c_len;
    best.filter(|&cost| cost <= threshold)
}

/// Returns the maximum allowed weighted edit distance for a query of length `q_len`.
#[must_use]
pub fn adaptive_threshold(q_len: usize) -> f64 {
    if q_len <= 3 {
        1.0
    } else {
        let len_f = f64::from(u32::try_from(q_len).unwrap_or(u32::MAX));
        (len_f * 0.35).min(2.0)
    }
}

fn folded_prefix_cost(q: &[char], c: &[char]) -> Option<f64> {
    if q.len() > c.len() {
        return None;
    }
    let mut total = 0.0_f64;
    for (&qc, &cc) in q.iter().zip(c.iter()) {
        let cost = char_sub_cost(qc, cc);
        if cost >= 0.5 {
            return None;
        }
        total += cost;
    }
    let prefix_bonus = if q.len() < c.len() { 0.1 } else { 0.0 };
    Some(total + prefix_bonus)
}

fn subsequence_cost(q: &[char], c: &[char]) -> Option<f64> {
    if let (Some(&q0), Some(&c0)) = (q.first(), c.first()) {
        if char_sub_cost(q0, c0) >= 0.5 {
            return None;
        }
    }

    let mut ci = 0_usize;
    let mut skipped = 0_usize;
    let mut fold_penalty = 0.0_f64;

    for &qc in q {
        let mut matched = false;
        while let Some(&cc) = c.get(ci) {
            ci += 1;
            let cost = char_sub_cost(qc, cc);
            if cost < 0.5 {
                fold_penalty += cost * 0.25;
                matched = true;
                break;
            }
            if cc.is_ascii_digit() {
                // Never jump over a digit while subsequence-matching.
                return None;
            }
            skipped += 1;
        }
        if !matched {
            return None;
        }
    }

    // Count trailing digits after the last matched char as forbidden unless prefix matched.
    if let Some(rest) = c.get(ci..) {
        if rest.iter().any(char::is_ascii_digit) {
            return None;
        }
        skipped += rest.len();
    }

    if skipped > q.len() {
        return None;
    }

    let extra_penalty = f64::from(u32::try_from(skipped).unwrap_or(u32::MAX)) * 0.06;
    Some(0.52 + extra_penalty + fold_penalty)
}

fn weighted_damerau_levenshtein(q: &[char], c: &[char], threshold: f64) -> Option<f64> {
    let m = q.len();
    let n = c.len();
    let width = n + 1;

    // Quick length-difference lower bound (if digits aren't involved, min cost is |m - n| * 1.0).
    let len_diff = m.abs_diff(n);
    if f64::from(u32::try_from(len_diff).unwrap_or(u32::MAX)) > threshold {
        return None;
    }

    let mut dp = vec![INF; (m + 1) * width];
    set_cell(&mut dp, width, 0, 0, 0.0);

    for i in 1..=m {
        let prev = get_cell(&dp, width, i - 1, 0);
        let del = q.get(i - 1).copied().map_or(INF, ins_del_cost);
        set_cell(&mut dp, width, i, 0, (prev + del).min(INF));
    }

    for j in 1..=n {
        let prev = get_cell(&dp, width, 0, j - 1);
        let ins = c.get(j - 1).copied().map_or(INF, ins_del_cost);
        set_cell(&mut dp, width, 0, j, (prev + ins).min(INF));
    }

    for i in 1..=m {
        let qc = q.get(i - 1).copied().unwrap_or('\0');
        let mut row_min = INF;

        for j in 1..=n {
            let cc = c.get(j - 1).copied().unwrap_or('\0');
            let del = get_cell(&dp, width, i - 1, j) + ins_del_cost(qc);
            let ins = get_cell(&dp, width, i, j - 1) + ins_del_cost(cc);
            let sub = get_cell(&dp, width, i - 1, j - 1) + char_sub_cost(qc, cc);

            let mut best = del.min(ins).min(sub);

            if i > 1 && j > 1 {
                let q_prev = q.get(i - 2).copied().unwrap_or('\0');
                let c_prev = c.get(j - 2).copied().unwrap_or('\0');
                if !qc.is_ascii_digit()
                    && !q_prev.is_ascii_digit()
                    && !cc.is_ascii_digit()
                    && !c_prev.is_ascii_digit()
                {
                    let c1 = char_sub_cost(q_prev, cc);
                    let c2 = char_sub_cost(qc, c_prev);
                    if c1 < 0.5 && c2 < 0.5 {
                        let trans = get_cell(&dp, width, i - 2, j - 2) + 0.55 + (c1 + c2) * 0.5;
                        best = best.min(trans);
                    }
                }
            }

            let clamped = best.min(INF);
            set_cell(&mut dp, width, i, j, clamped);
            row_min = row_min.min(clamped);
        }

        // Early abort when even the best possible continuation exceeds threshold + 1.0
        // (note: subsequent transposition cannot reduce below row_min - 1.0).
        if row_min > threshold + 1.0 {
            return None;
        }
    }

    let final_cost = get_cell(&dp, width, m, n);
    if final_cost >= INF * 0.5 {
        None
    } else {
        Some(final_cost)
    }
}

fn get_cell(dp: &[f64], width: usize, row: usize, col: usize) -> f64 {
    dp.get(row * width + col).copied().unwrap_or(INF)
}

fn set_cell(dp: &mut [f64], width: usize, row: usize, col: usize, val: f64) {
    if let Some(slot) = dp.get_mut(row * width + col) {
        *slot = val;
    }
}

fn ins_del_cost(ch: char) -> f64 {
    if ch.is_ascii_digit() {
        INF
    } else {
        1.0
    }
}

fn char_sub_cost(q: char, c: char) -> f64 {
    if q == c {
        return 0.0;
    }
    if q.is_ascii_digit() || c.is_ascii_digit() {
        return INF;
    }
    let q_low = fold_lower(q);
    let c_low = fold_lower(c);
    if q_low == c_low {
        return 0.2;
    }
    if fold_tr_ascii(q_low) == fold_tr_ascii(c_low) {
        return 0.4;
    }
    if is_qwerty_adjacent(q_low, c_low) {
        return 0.7;
    }
    1.0
}

const fn fold_lower(ch: char) -> char {
    match ch {
        'A'..='Z' => ch.to_ascii_lowercase(),
        'İ' => 'i',
        'Ş' => 'ş',
        'Ğ' => 'ğ',
        'Ü' => 'ü',
        'Ö' => 'ö',
        'Ç' => 'ç',
        other => other,
    }
}

const fn fold_tr_ascii(ch: char) -> char {
    match fold_lower(ch) {
        'ı' | 'i' => 'i',
        'ş' => 's',
        'ğ' => 'g',
        'ü' => 'u',
        'ö' => 'o',
        'ç' => 'c',
        other => other,
    }
}

fn is_qwerty_adjacent(a: char, b: char) -> bool {
    let a = fold_tr_ascii(a);
    let b = fold_tr_ascii(b);
    let neighbors = match a {
        'q' => "wa",
        'w' => "qeas",
        'e' => "wrsd",
        'r' => "etdf",
        't' => "ryfg",
        'y' => "tugh",
        'u' => "yihj",
        'i' => "uojk",
        'o' => "iplk",
        'p' => "ol",
        'a' => "qwsz",
        's' => "awedxz",
        'd' => "serfcx",
        'f' => "drtgvc",
        'g' => "ftyhbv",
        'h' => "gyujnb",
        'j' => "huikmn",
        'k' => "jiolm",
        'l' => "kop",
        'z' => "asx",
        'x' => "zsdc",
        'c' => "xdfv",
        'v' => "cfgb",
        'b' => "vghn",
        'n' => "bhjm",
        'm' => "njk",
        _ => "",
    };
    neighbors.contains(b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scores_prefix_subsequence_transposition_and_qwerty() {
        assert_eq!(score("repos", "repos"), Some(0.0));
        assert_eq!(score("rep", "repos"), Some(0.1));

        let sub = score("reps", "repos");
        assert!(sub.is_some_and(|s| (0.5..0.6).contains(&s)), "got {sub:?}");

        let trans = score("reops", "repos");
        assert!(
            trans.is_some_and(|s| (0.54..=0.65).contains(&s)),
            "got {trans:?}"
        );

        let qwerty = score("dsoace9", "dspace9");
        assert!(
            qwerty.is_some_and(|s| (0.65..=0.75).contains(&s)),
            "got {qwerty:?}"
        );
    }

    #[test]
    fn rejects_digit_changes_strictly_while_allowing_prefix() {
        assert!(score("dspace", "dspace9").is_some());
        assert_eq!(score("dspace7", "dspace9"), None);
        assert_eq!(score("log.1", "log.2"), None);
        assert_eq!(score("eth0", "eth1"), None);
        assert_eq!(score("dsoace", "dspace9"), None);
    }

    #[test]
    fn handles_turkish_characters_without_panics() {
        let tr = score("sisli", "şişli");
        assert!(tr.is_some_and(|s| s <= 1.0), "got {tr:?}");

        let upper_i = score("istanbul", "İstanbul");
        assert!(upper_i.is_some_and(|s| s <= 0.5), "got {upper_i:?}");
    }

    #[test]
    fn avoids_single_char_unrelated_typos_while_keeping_prefixes() {
        assert_eq!(score(".", "w"), None);
        assert_eq!(score("a", "b"), None);
        assert_eq!(score("d", "dspace9"), Some(0.1));
    }

    #[test]
    fn adjacent_transposition_beats_scattered_subsequences() {
        let grep = score("gerp", "grep");
        assert!(
            grep.is_some_and(|s| (0.54..=0.56).contains(&s)),
            "got {grep:?}"
        );

        for distractor in [
            "gearp",
            "getrlimit",
            "pgrep",
            "gpg-error",
            "dpkg-genbuildinfo",
            "getpeername",
        ] {
            let other = score("gerp", distractor);
            assert!(
                other.is_none_or(|o| grep.is_some_and(|g| g < o)),
                "expected grep ({grep:?}) < {distractor} ({other:?})"
            );
        }
    }
}
