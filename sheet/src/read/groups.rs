//! Codes that may not share a block: two of one modal group, a motion code with G28 or G30, and
//! two codes for the torch.
//! Provenance: ncfacts claims (`data/ncfacts/tormach-pathpilot.jsonl`: `in_modal_group` of the
//! qualifier `plasma`, Tormach UM10770 p.117-118; `conflicts_with` of G00 and G01, p.122-123; M6
//! and G95 from `linuxcnc.jsonl`, p.924). G02 and G03 with G28 or G30, and two torch codes: our own
//! rule, since the block has no one meaning that we know.

use gcode_sim::catalog::tr;
use nc_lint::token::Code;

use crate::codes::{Act, Table};

/// The modal group of a code that the reader accepts. A code that is not here is in no group that
/// we know, or it is an error by itself.
fn group(c: Code) -> Option<u8> {
    Some(match c {
        ('G', 40 | 280 | 281 | 300 | 301) => 0,
        ('G', 0 | 10 | 20 | 30 | 800) => 1,
        ('G', 170) => 2,
        ('G', 900 | 910) => 3,
        ('G', 901 | 911) => 4,
        ('G', 930 | 940 | 950) => 5,
        ('G', 200 | 210) => 6,
        ('G', 400 | 410 | 420 | 411 | 421) => 7,
        ('G', 430 | 490) => 8,
        ('G', 980 | 990) => 10,
        ('G', 540 | 550 | 560 | 570 | 580 | 590 | 591 | 592 | 593) => 12,
        ('G', 610 | 611 | 640) => 13,
        ('M', 0 | 10 | 20 | 300) => 4,
        ('M', 60) => 6,
        ('M', 70 | 80 | 90) => 8,
        ('M', 480 | 490) => 9,
        _ => return None,
    })
}

fn name(c: Code) -> String {
    format!("{}{}", c.0, c.1 as f64 / 10.0)
}

/// Why the codes of one block cannot be together: the rule and the text.
pub(super) fn conflict(t: &Table, codes: &[Code]) -> Option<(&'static str, String)> {
    let lacking = |c: &&Code| t.lacks.contains(c) && t.act(**c).is_none();
    if let Some(&c) = codes.iter().find(lacking) {
        let text = tr!(
            "sheet.read.groups.not_in_standard",
            code = name(c),
            control = t.name
        );
        return Some(("not-interpreted", text));
    }
    for (i, &b) in codes.iter().enumerate() {
        for &a in &codes[..i] {
            let both = tr!(
                "sheet.read.groups.both_in_one_block",
                first = name(a),
                second = name(b)
            );
            let torch = |c| {
                use Act::{AbrasiveOff, AbrasiveOn, Off, On, Probe};
                matches!(t.act(c), Some(On | Off | Probe | AbrasiveOn | AbrasiveOff))
            };
            if torch(a) && torch(b) {
                let text = tr!("sheet.read.groups.comes_first_not_known", both = both);
                return Some(("order-not-known", text));
            }
            // The control allows M7 and M8 together.
            let coolants = matches!((a, b), (('M', 70), ('M', 80)) | (('M', 80), ('M', 70)));
            if a.0 == b.0 && group(a).is_some() && group(a) == group(b) && !coolants {
                let text = tr!("sheet.read.groups.they_modal_group_block", both = both);
                return Some(("modal-group", text));
            }
            let moves = |c| matches!(c, ('G', 0 | 10 | 20 | 30));
            let home = |c| matches!(c, ('G', 280 | 300));
            if (moves(a) && home(b)) || (home(a) && moves(b)) {
                let text = tr!("sheet.read.groups.both_use_axis_words", both = both);
                return Some(("modal-group", text));
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use nc_lint::token::parse_code;

    use super::*;

    #[test]
    fn the_groups_are_the_ones_of_the_plasma_manual() {
        let path =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../data/ncfacts/tormach-pathpilot.jsonl");
        let facts = ncfacts::load_file(&path).unwrap();
        let mut compared = 0;
        for f in facts
            .iter()
            .filter(|f| f.qualifier == "plasma" && f.predicate == "in_modal_group")
        {
            let Ok(code) = parse_code(&f.subject) else {
                continue;
            };
            if let Some(g) = group(code) {
                assert_eq!(g.to_string(), f.object, "{}", f.subject);
                compared += 1;
            }
        }
        assert!(compared >= 25, "only {compared} facts compared");
    }
}
