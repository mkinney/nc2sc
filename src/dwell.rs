//! The time of a dwell, G4 (#105): none, or one that the control does not take. An error where a fact
//! says so, and else a warning. Grbl, grblHAL and Okuma refuse such a block in their own readers.
//! Provenance: ncfacts claims (data/ncfacts, page-checked; the pages are named below), in our own
//! words.

use nc_lint::token::{Block, Word};

use crate::dialect::Control;
use crate::interp::Interp;
use crate::issue::Severity;
use crate::sinumerik_lex::{Line, Value};

/// The words that can be the time: LinuxCNC p.937, PathPilot 1100MX programming p.8, Haas 96-8210
/// Rev V p.366, Mach3 p.122, FANUC America D74F-0210-PB11/02.1 p.139, Centroid p.244, Mach4 p.17.
/// The Mazak facts name X (H740PB0041E p.113); a P is taken as a time there too.
fn time_words(c: Control) -> &'static [char] {
    match c {
        Control::LinuxCnc | Control::Tormach | Control::Haas | Control::Mach3 => &['P'],
        Control::Fanuc | Control::Centroid | Control::Mazak => &['P', 'X'],
        Control::Mach4 => &['P', 'X', 'U'],
        Control::Grbl | Control::GrblHal | Control::Okuma | Control::Sinumerik => &[],
    }
}

/// What a dwell with no time is. Centroid takes 0.01 s (p.244), and `mach.rs` reports Mach.
fn no_time(c: Control) -> Option<Severity> {
    match c {
        Control::LinuxCnc | Control::Tormach | Control::Haas | Control::Fanuc => {
            Some(Severity::Error)
        }
        Control::Mazak => Some(Severity::Warning),
        _ => None,
    }
}

/// The least and the most seconds: Haas Mill Programming Workbook 2015 p.32, Centroid p.244.
fn range(c: Control) -> Option<(f64, f64)> {
    match c {
        Control::Haas => Some((0.001, 1000.0)),
        Control::Centroid => Some((0.01, 327.67)),
        _ => None,
    }
}

/// The time is one that the control takes, or the finding.
fn check(c: Control, w: &Word) -> Option<(Severity, String)> {
    let v = w.value?;
    if v < 0.0 {
        // LinuxCNC p.937, PathPilot p.8, and below the range of Haas and Centroid.
        let sure = matches!(c, Control::LinuxCnc | Control::Tormach) || range(c).is_some();
        return Some(if sure {
            let text = "the control does not take a time below zero";
            (Severity::Error, text.into())
        } else {
            let text = "a time below zero, and no fact says what the control does";
            (Severity::Warning, text.into())
        });
    }
    let (min, max) = range(c)?;
    // Haas reads a P without a decimal point in ms (96-8210 Rev V p.366).
    let ms = c == Control::Haas && !w.has_decimal;
    let seconds = if ms { v / 1000.0 } else { v };
    (!(min..=max).contains(&seconds)).then(|| {
        let text = format!("the time is not in the control's range, {min} to {max} s");
        (Severity::Warning, text)
    })
}

impl Interp<'_> {
    /// Reports the time of a G4 block that the control does not take.
    pub(crate) fn check_dwell(&mut self, b: &Block) {
        if !b.has_code(('G', 40)) {
            return;
        }
        let control = self.d.control;
        let letters = time_words(control);
        let times = || b.words.iter().filter(|w| letters.contains(&w.letter));
        if times().next().is_none()
            && let Some(severity) = no_time(control)
        {
            let names: Vec<String> = letters.iter().map(char::to_string).collect();
            let text = format!("G4 without a time ({}) on {control:?}", names.join(" or "));
            self.issue(b.line, severity, "dwell", text);
        }
        // Centroid reads X only when there is no P (p.244).
        let p_only = control == Control::Centroid && b.has('P');
        let read = times().filter(|w| !p_only || w.letter == 'P');
        for (severity, text) in read.filter_map(|w| check(control, w)) {
            self.issue(b.line, severity, "dwell", format!("G4: {text}"));
        }
    }

    /// The time of a SINUMERIK G4 is F (p.369, optional there). An S beside it is not checked.
    pub(crate) fn sinumerik_dwell(&mut self, line: usize, b: &Line) {
        let text = match b.get("F") {
            None if !b.has("S") => "G4 without F: no fact says how long it is",
            Some(Value::Plain(f)) if f < 0.0 => {
                "G4 with an F below zero: no fact says what the control does"
            }
            _ => return,
        };
        self.issue(line, Severity::Warning, "dwell", text.into());
    }
}
