//! The lines of a Sodick program that are no blocks of words: the table of conditions and offsets
//! at its head, the corner control and the flags.
//! Provenance: ncfacts claims (`data/ncfacts/sodick-edm.jsonl`: `condition-header`, `DIGIT`,
//! `Q_ACC`, `Q_AIC`, `FLAG2D0`, `FLAG2D1`, `TP`, `TN`, `CRT`).

/// What such a line does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Plain {
    /// Nothing that moves the wire: a condition, the corner control, a taper height, a message.
    Nothing,
    /// The value of an offset register. How many of its digits are decimals is a setting of the
    /// control (`DIGIT`), so the value is not read here.
    Register(u32),
    /// M01 stops from here on, or it does not.
    OptionalStop(bool),
}

/// The text without what is in round brackets, in upper case and with no spaces.
pub(super) fn bare(line: &str) -> String {
    let mut depth = false;
    line.chars()
        .filter(|c| {
            match c {
                '(' => depth = true,
                ')' => {
                    depth = false;
                    return false;
                }
                _ => {}
            }
            !depth && !c.is_whitespace()
        })
        .collect::<String>()
        .to_ascii_uppercase()
}

fn number(text: &str) -> bool {
    text.parse::<f64>().is_ok_and(f64::is_finite)
}

/// `None`: the line is a block of words.
pub fn plain(line: &str) -> Option<Plain> {
    let up = line.trim().to_ascii_uppercase();
    for name in ["Q_ACC(", "Q_AIC("] {
        if let Some(rest) = up.strip_prefix(name) {
            let args = rest.trim_end_matches(';').trim_end().strip_suffix(')')?;
            return args
                .split(',')
                .all(|a| number(a.trim()))
                .then_some(Plain::Nothing);
        }
    }
    let text = bare(line);
    let text = text.trim_end_matches(';');
    match text {
        "FLAG2D0" => return Some(Plain::OptionalStop(false)),
        "FLAG2D1" => return Some(Plain::OptionalStop(true)),
        "CRT" => return Some(Plain::Nothing),
        _ => {}
    }
    if let Some(v) = text.strip_prefix("TP").or(text.strip_prefix("TN")) {
        return number(v).then_some(Plain::Nothing);
    }
    let (name, value) = text.split_once('=')?;
    let digits = name.strip_prefix(['C', 'H'])?;
    let whole = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_digit());
    let values = value
        .chars()
        .all(|c| c.is_ascii_digit() || matches!(c, '+' | '-' | '.'));
    if !whole(digits) || value.is_empty() || !values {
        return None;
    }
    if name.starts_with('C') {
        Some(Plain::Nothing)
    } else {
        digits.parse().ok().map(Plain::Register)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_head_of_a_program_is_known_and_blocks_are_left() {
        for (line, want) in [
            ("C001 = 003 014 2215 000 243 +013.0", Some(Plain::Nothing)),
            ("H001 = +000000870 (ROUGH)", Some(Plain::Register(1))),
            ("Q_AIC(2,1,0.5,-3,0)", Some(Plain::Nothing)),
            ("FLAG2D0", Some(Plain::OptionalStop(false))),
            ("TP5.", Some(Plain::Nothing)),
            ("CRT (ROUGH CUT)", Some(Plain::Nothing)),
            ("Q_AIC(2,G01 X5)", None),
            ("H001=X5", None),
            ("X=5", None),
            ("FLAG3D0500", None),
            ("TPX5", None),
            ("C001", None),
            ("G01 X5. (C001 = 5)", None),
        ] {
            assert_eq!(plain(line), want, "{line}");
        }
    }
}
