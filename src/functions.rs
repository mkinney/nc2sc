//! The functions of a macro formula on FANUC and Haas, such as `SIN[#1]` and `FIX[#1/2]` (#205):
//! their names on each control, and their values. Where the result depends on a setting of the
//! control, or no page gives it, there is an error and no value.
//! Provenance: the claims of CamCraftLabs `fanuc-macro-b` (B-63944EN/02 p.445-451) and the ncfacts
//! claims of Haas (96-8210 p.301, p.331 and p.332), in our own words; our own code.

use crate::catalog::{t, tr};

/// How near to a step of FIX, FUP or ROUND a value is in doubt: a 7 of Haas may be 6.999999
/// (96-8210 p.301), and FANUC names the same doubt for FIX (B-63944EN/02 p.450).
const NEAR_STEP: f64 = 1e-6;

/// The largest argument of EXP: a FANUC with a setting for short numbers takes no more (p.451).
const MAX_EXP: f64 = 110.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Function {
    Sin,
    Cos,
    Tan,
    Asin,
    Acos,
    Atan,
    Sqrt,
    Abs,
    Ln,
    Exp,
    Round,
    Fix,
    Fup,
}

/// The names that a control reads.
pub(crate) type Names = &'static [(&'static str, Function)];

/// B-63944EN/02 p.445 to p.448. The short names are the ones that these pages show; the others that
/// it says there are ("most" functions, p.448) are not listed there.
pub(crate) const FANUC: Names = &[
    ("SIN", Function::Sin),
    ("COS", Function::Cos),
    ("TAN", Function::Tan),
    ("ASIN", Function::Asin),
    ("ACOS", Function::Acos),
    ("ATAN", Function::Atan),
    ("ATN", Function::Atan),
    ("SQRT", Function::Sqrt),
    ("SQR", Function::Sqrt),
    ("ABS", Function::Abs),
    ("LN", Function::Ln),
    ("EXP", Function::Exp),
    ("ROUND", Function::Round),
    ("RND", Function::Round),
    ("RO", Function::Round),
    ("FIX", Function::Fix),
    ("FI", Function::Fix),
    ("FUP", Function::Fup),
];

/// 96-8210 p.331.
pub(crate) const HAAS: Names = &[
    ("SIN", Function::Sin),
    ("COS", Function::Cos),
    ("TAN", Function::Tan),
    ("ASIN", Function::Asin),
    ("ACOS", Function::Acos),
    ("ATAN", Function::Atan),
    ("SQRT", Function::Sqrt),
    ("ABS", Function::Abs),
    ("ROUND", Function::Round),
    ("FIX", Function::Fix),
];

/// The function with this name, in capitals or not.
pub(crate) fn find(names: Names, word: &str) -> Option<Function> {
    let mut all = names.iter();
    all.find(|n| n.0.eq_ignore_ascii_case(word)).map(|n| n.1)
}

/// The function whose name the text starts with, when a bracket comes next, and the text from there.
pub(crate) fn after_name(text: &str) -> Option<(Function, &str)> {
    let end = text.find(|c: char| !c.is_ascii_alphabetic())?;
    let (word, rest) = text.split_at(end);
    let rest = rest.trim_start();
    let f = find(FANUC, word)?;
    rest.starts_with('[').then_some((f, rest))
}

impl Function {
    /// The value for `v`; angles are in degrees. `ranges`: a page of the control gives the range of
    /// ACOS and ATAN (B-63944EN/02 p.446 and p.447). That of ASIN is a setting there.
    pub fn of(self, v: f64, ranges: bool) -> Result<f64, String> {
        let known = match self {
            Function::Asin => v >= 0.0,
            Function::Acos | Function::Atan => ranges || v >= 0.0,
            _ => true,
        };
        if !known {
            return Err(t("functions.angle_range").into());
        }
        let allowed = match self {
            Function::Asin | Function::Acos => (-1.0..=1.0).contains(&v),
            Function::Sqrt => v >= 0.0,
            Function::Ln => v > 0.0,
            Function::Exp => v <= MAX_EXP,
            Function::Tan => v.to_radians().cos().abs() > 1e-9,
            _ => true,
        };
        if !allowed {
            return Err(tr!("functions.no_value", value = v));
        }
        let size = v.abs().max(1.0) * NEAR_STEP;
        let doubt = match self {
            Function::Fix | Function::Fup => !self.on_step(v) && (v - v.round()).abs() <= size,
            // No page says where a half goes on FANUC, or a half below zero on Haas.
            Function::Round => (v.abs().fract() - 0.5).abs() <= size,
            _ => false,
        };
        if doubt {
            return Err(tr!("functions.near_step", value = v));
        }
        Ok(match self {
            Function::Sin => v.to_radians().sin(),
            Function::Cos => v.to_radians().cos(),
            Function::Tan => v.to_radians().tan(),
            Function::Asin => v.asin().to_degrees(),
            Function::Acos => v.acos().to_degrees(),
            Function::Atan => v.atan().to_degrees(),
            Function::Sqrt => v.sqrt(),
            Function::Abs => v.abs(),
            Function::Ln => v.ln(),
            Function::Exp => v.exp(),
            Function::Round => v.round(),
            Function::Fix => v.trunc(),
            // Away from zero: -1.2 gives -2 (p.448).
            Function::Fup => v.abs().ceil().copysign(v),
        })
    }

    /// `v` is a whole number here, but the control may have one that is a little less or more: then
    /// FIX gives one less, or FUP one more.
    pub fn on_step(self, v: f64) -> bool {
        matches!(self, Function::Fix | Function::Fup) && v.fract() == 0.0
    }

    /// The result is a whole number, also when the argument is a little less or more in the control.
    pub fn whole(self) -> bool {
        matches!(self, Function::Fix | Function::Fup | Function::Round)
    }
}

/// The angle of `ATAN[a]/[b]` on FANUC. It is 0 to 360 degrees or -180 to 180 by a setting (p.446):
/// the two are the same from 0 to 180.
pub(crate) fn atan_of_two(a: f64, b: f64) -> Result<f64, String> {
    if a < 0.0 {
        return Err(t("functions.angle_range").into());
    }
    if a == 0.0 && b == 0.0 {
        return Err(t("functions.atan_of_zeros").into());
    }
    // A -0.0 would give -180.
    Ok((a + 0.0).atan2(b).to_degrees())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(found: Result<f64, String>, wanted: f64) -> bool {
        found.is_ok_and(|v| (v - wanted).abs() < 1e-9)
    }

    #[test]
    fn the_values() {
        use Function::*;
        for (f, v, wanted) in [
            (Sin, 30.0, 0.5),
            (Cos, 60.0, 0.5),
            (Cos, 180.0, -1.0),
            (Tan, 45.0, 1.0),
            (Asin, 0.5, 30.0),
            (Acos, 0.5, 60.0),
            (Acos, -1.0, 180.0),
            (Atan, 1.0, 45.0),
            (Atan, -1.0, -45.0),
            (Sqrt, 2.25, 1.5),
            (Abs, -3.5, 3.5),
            (Ln, 1.0, 0.0),
            (Exp, 0.0, 1.0),
            (Round, 1.4, 1.0),
            (Round, -1.6, -2.0),
            (Fix, 1.2, 1.0),
            (Fix, -1.2, -1.0),
            (Fix, 3.0, 3.0),
            (Fup, 1.2, 2.0),
            (Fup, -1.2, -2.0),
            (Fup, 3.0, 3.0),
        ] {
            assert!(close(f.of(v, true), wanted), "{f:?} {v}");
        }
    }

    #[test]
    fn what_has_no_sure_value() {
        use Function::*;
        for (f, v) in [
            (Asin, -0.5),
            (Asin, 1.1),
            (Acos, -1.1),
            (Tan, 90.0),
            (Tan, -270.0),
            (Sqrt, -0.1),
            (Ln, 0.0),
            (Exp, 111.0),
            (Fix, 2.999_999_9),
            (Fix, 3.000_000_1),
            (Fup, 3.000_000_1),
            (Fix, 0.1 * 3.0 * 10.0),
            (Round, 2.5),
            (Round, -2.5),
            (Round, 2.499_999_9),
        ] {
            assert!(f.of(v, true).is_err(), "{f:?} {v}");
        }
        // Haas: no page gives the range of these.
        assert!(Acos.of(-0.5, false).is_err() && Atan.of(-1.0, false).is_err());
        assert!(close(Atan.of(1.0, false), 45.0));
    }

    #[test]
    fn the_angle_of_two_sides() {
        for (a, b, wanted) in [
            (1.0, 1.0, 45.0),
            (1.0, -1.0, 135.0),
            (0.0, -1.0, 180.0),
            (-0.0, -1.0, 180.0),
            (0.0, 1.0, 0.0),
            (2.0, 0.0, 90.0),
        ] {
            assert!(close(atan_of_two(a, b), wanted), "{a} {b}");
        }
        assert!(atan_of_two(-1.0, 1.0).is_err());
        assert!(atan_of_two(0.0, 0.0).is_err());
    }

    #[test]
    fn a_name_needs_its_bracket() {
        assert_eq!(after_name("sin [#1]"), Some((Function::Sin, "[#1]")));
        for no in ["SIN", "SIN 3", "SINE[3]", "[3]", "", "MOD[3]"] {
            assert_eq!(after_name(no), None, "{no}");
        }
    }
}
