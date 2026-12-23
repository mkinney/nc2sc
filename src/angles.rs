//! The point angles of drills and spot drills whose comments give none (#54), moved here from
//! `tools.rs` for the 400-line limit. Provenance: our own rules.

use crate::catalog::{t, tr};

/// The point angles to use for a drill or a spot drill whose comments give a diameter and no
/// angle (#54). `None` assumes nothing: the tool has no shape, an error. An angle in the comment
/// or in the tool table always wins, and each tool cut with an assumed angle is a warning.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct AssumedAngles {
    pub drill: Option<f64>,
    pub spot: Option<f64>,
}

impl AssumedAngles {
    /// Each angle that is given is above 0 and below 180 degrees. The engine checks this itself
    /// ([`crate::run`]), so every caller gets the same refusal.
    pub fn check(&self) -> Result<(), String> {
        let each = [
            (t("angles.drill_angle"), self.drill),
            (t("angles.spot_drill_angle"), self.spot),
        ];
        for (what, a) in each {
            if let Some(a) = a {
                angle(what, a)?;
            }
        }
        Ok(())
    }
}

/// An included angle (degrees) as an option gives it: above 0 and below 180.
pub fn angle(what: &str, v: f64) -> Result<f64, String> {
    if v.is_finite() && v > 0.0 && v < 180.0 {
        Ok(v)
    } else {
        Err(tr!("angles.angle_must_above_below", what = what))
    }
}

/// A drill is a spot drill when its comment has the word `spot` (in any case; words are split at
/// each character that is not a letter or a digit), as in `1/4 spot drill` or `SPOT-DRILL`. Any
/// other text, `drill` or `spotface` too, is a plain drill: when it is not clear, it is a drill.
pub fn is_spot(text: &str) -> bool {
    has_word(text, "spot")
}

/// `text` has `word` in any case, with words split at each character that is not a letter or a
/// digit.
fn has_word(text: &str, word: &str) -> bool {
    text.split(|c: char| !c.is_ascii_alphanumeric())
        .any(|w| w.eq_ignore_ascii_case(word))
}
