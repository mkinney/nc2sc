//! What the codes of the Sodick wire EDM controls do: a closed table for each. A code that is not
//! here is an error.
//! Provenance: ncfacts claims (`data/ncfacts/sodick-edm.jsonl`, page-checked), in our own words;
//! `sheet/tests/wire_words.rs` compares each table with them.

use gcode_sim::catalog::{t, tr};
use gcode_sim::issue::Units;
use nc_lint::token::Code;

/// What one code does to the wire's path.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Act {
    /// G00 to G03: the motion code of the blocks from here on.
    Motion,
    /// G04: X is a time, not a place.
    Dwell,
    Units(Units),
    /// G90 (true) and G91.
    Absolute(bool),
    /// G92: gives the place of the wire its coordinates.
    SetPosition,
    /// G41 (1) and G42 (-1): the wire goes to the left or to the right of the path by H.
    Offset(f64),
    OffsetOff,
    /// G51 and G52: the wire leans by A.
    Lean,
    /// Four-axis cutting.
    FourAxis,
    Thread,
    CutWire,
    Stop,
    /// M01: a stop only when the control is set so.
    OptionalStop,
    End,
    /// Changes nothing that is followed here.
    Nothing,
}

/// One control: its codes, and the name of its manual in the facts.
#[derive(Debug)]
pub struct Codes {
    pub name: &'static str,
    /// The `qualifier` of its facts.
    pub manual: &'static str,
    pub acts: &'static [(Code, Act)],
}

pub const MARK25: Codes = Codes {
    name: "sodick-mark25",
    manual: "Mark25",
    acts: &[
        (('G', 0), Act::Motion),
        (('G', 10), Act::Motion),
        (('G', 20), Act::Motion),
        (('G', 30), Act::Motion),
        (('G', 40), Act::Dwell),
        (('G', 110), Act::Nothing),
        (('G', 120), Act::Nothing),
        (('G', 130), Act::Nothing),
        (('G', 140), Act::Nothing),
        (('G', 150), Act::Nothing),
        (('G', 200), Act::Units(Units::Inch)),
        (('G', 210), Act::Units(Units::Mm)),
        (('G', 220), Act::Nothing),
        (('G', 230), Act::Nothing),
        (('G', 290), Act::Nothing),
        (('G', 400), Act::OffsetOff),
        (('G', 410), Act::Offset(1.0)),
        (('G', 420), Act::Offset(-1.0)),
        (('G', 500), Act::Nothing),
        (('G', 510), Act::Lean),
        (('G', 520), Act::Lean),
        (('G', 740), Act::FourAxis),
        (('G', 750), Act::Nothing),
        (('G', 900), Act::Absolute(true)),
        (('G', 910), Act::Absolute(false)),
        (('G', 920), Act::SetPosition),
        (('G', 1040), Act::Dwell),
        (('G', 1050), Act::Nothing),
        (('G', 1400), Act::Nothing),
        (('G', 1410), Act::FourAxis),
        (('G', 1420), Act::FourAxis),
        (('M', 0), Act::Stop),
        (('M', 10), Act::OptionalStop),
        (('M', 20), Act::End),
        (('T', 800), Act::Nothing),
        (('T', 810), Act::Nothing),
        (('T', 820), Act::Nothing),
        (('T', 830), Act::Nothing),
        (('T', 840), Act::Nothing),
        (('T', 850), Act::Nothing),
        (('T', 860), Act::Nothing),
        (('T', 870), Act::Nothing),
        (('T', 880), Act::Nothing),
        (('T', 890), Act::Nothing),
        (('T', 900), Act::CutWire),
        (('T', 910), Act::Thread),
        (('T', 940), Act::Nothing),
        (('T', 960), Act::Nothing),
        (('T', 970), Act::Nothing),
    ],
};

/// No G20 or G21: the unit is a setting of this control (`INIT INCH`).
pub const LN2W: Codes = Codes {
    name: "sodick-ln2w",
    manual: "LN1W/LN2W",
    acts: &[
        (('G', 0), Act::Motion),
        (('G', 10), Act::Motion),
        (('G', 20), Act::Motion),
        (('G', 30), Act::Motion),
        (('G', 110), Act::Nothing),
        (('G', 120), Act::Nothing),
        (('G', 290), Act::Nothing),
        (('G', 400), Act::OffsetOff),
        (('G', 410), Act::Offset(1.0)),
        (('G', 420), Act::Offset(-1.0)),
        (('G', 500), Act::Nothing),
        (('G', 510), Act::Lean),
        (('G', 520), Act::Lean),
        (('G', 740), Act::FourAxis),
        (('G', 900), Act::Absolute(true)),
        (('G', 910), Act::Absolute(false)),
        (('G', 920), Act::SetPosition),
        (('G', 1310), Act::Nothing),
        (('G', 1320), Act::Nothing),
        (('G', 1360), Act::Nothing),
        (('M', 0), Act::Stop),
        (('M', 10), Act::OptionalStop),
        (('M', 20), Act::End),
        (('M', 360), Act::Nothing),
        (('M', 460), Act::Nothing),
        (('T', 820), Act::Nothing),
        (('T', 830), Act::Nothing),
        (('T', 840), Act::Nothing),
        (('T', 850), Act::Nothing),
        (('T', 900), Act::CutWire),
        (('T', 910), Act::Thread),
        (('T', 960), Act::Nothing),
        (('T', 970), Act::Nothing),
    ],
};

/// The 60 work coordinate systems G054 to G958; G959 is the machine's own.
pub fn work_offset(c: Code) -> bool {
    c.0 == 'G' && c.1 < 9590 && c.1 % 10 == 0 && (54..=59).contains(&(c.1 / 10 % 100))
}

/// The modal group: two codes of one group in a block have no one meaning.
pub fn group(a: Act) -> u8 {
    match a {
        // G92 and a dwell take the axis words of a move.
        Act::Motion | Act::SetPosition | Act::Dwell => 1,
        Act::Units(_) => 2,
        Act::Absolute(_) => 3,
        Act::Offset(_) | Act::OffsetOff => 4,
        Act::Thread | Act::CutWire => 5,
        Act::Stop | Act::OptionalStop | Act::End => 6,
        Act::Lean | Act::FourAxis => 7,
        Act::Nothing => 0,
    }
}

impl Codes {
    pub fn by_name(name: &str) -> Option<&'static Codes> {
        [&MARK25, &LN2W].into_iter().find(|c| c.name == name)
    }

    pub fn act(&self, c: Code) -> Option<Act> {
        self.acts.iter().find(|(k, _)| *k == c).map(|(_, a)| *a)
    }

    /// The code changes nothing on the other Sodick control, and no fact names it for this one.
    pub fn nothing_elsewhere(&self, c: Code) -> bool {
        [&MARK25, &LN2W]
            .into_iter()
            .any(|o| o.name != self.name && o.act(c) == Some(Act::Nothing))
    }

    /// What the manual says about the block of G40.
    pub fn offset_off(&self) -> &'static str {
        if self.name == MARK25.name {
            t("sheet.wire.codes.old_offset_off")
        } else {
            t("sheet.wire.codes.new_offset_off")
        }
    }

    /// Where the rules come from, for the report (pages of the PDF).
    pub fn sources(&self) -> Vec<String> {
        const OLD: &str = "Sodick Wire EDM Machine Operation, Mark 21 and Mark 25 (June 1998)";
        const NEW: &str = "Sodick Wire EDM Training, LN1W/LN2W, 6300015 (January 2012)";
        if self.name == MARK25.name {
            vec![
                tr!("sheet.wire.codes.old_motion", manual = OLD),
                tr!("sheet.wire.codes.old_offset", manual = OLD),
                tr!("sheet.wire.codes.old_wire", manual = OLD),
                tr!("sheet.wire.codes.old_position", manual = OLD),
            ]
        } else {
            vec![
                tr!("sheet.wire.codes.new_codes", manual = NEW),
                tr!("sheet.wire.codes.new_offset", manual = NEW),
                tr!("sheet.wire.codes.new_unit", manual = NEW),
            ]
        }
    }
}
