//! The parts of a tool that do not cut, as the tool table gives them (#17): the shank above the
//! flutes and the holder above the stick-out, each a cylinder on the tool axis.
//! Provenance: our own geometry and our own table format.

use crate::catalog::{f3, t, tr};
use crate::comments::quote;

/// What does not cut of one tool, in millimetres from the tip up.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Body {
    /// The cutting length: the shank starts here.
    pub flute: Option<f64>,
    /// The shank diameter; the cutter's when it is not given.
    pub shank: Option<f64>,
    /// From the tip to the lower face of the holder.
    pub stickout: Option<f64>,
    /// The holder's cylinders (diameter, length), from its lower face up.
    pub holder: Vec<(f64, f64)>,
    /// The diameter of the spindle nose above the holder; it is the machine's, not in the table (#13).
    pub nose: Option<f64>,
}

/// One cylinder that must not go into stock. It is taken to go up without an end: what is above it
/// (the rest of the holder, the spindle) follows it down.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Part {
    /// `shank`, `holder` or `nose`.
    pub what: &'static str,
    pub radius: f64,
    /// Height of its lower face above the tip.
    pub up: f64,
}

impl Body {
    /// Reads the field `key=value` of a tool table line, with lengths in the unit `scale` (mm per
    /// unit). `Ok(false)`: not a field of the body.
    pub fn set(&mut self, key: &str, value: &str, scale: f64) -> Result<bool, String> {
        let num = |s: &str| match s.parse::<f64>() {
            Ok(v) if v.is_finite() && v > 0.0 && (v * scale).is_finite() => Ok(v * scale),
            _ => Err(tr!(
                "body.not_number_above",
                key = key,
                value = quote(value)
            )),
        };
        let slot = match key {
            "flute" => &mut self.flute,
            "shank" => &mut self.shank,
            "stickout" => &mut self.stickout,
            "holder" => {
                if !self.holder.is_empty() {
                    return Err(t("body.holder_given_twice").into());
                }
                for c in value.split(',') {
                    let (d, l) = c.split_once(['x', 'X']).ok_or_else(|| {
                        tr!("body.holder_not_diameter_length", value = quote(value))
                    })?;
                    self.holder.push((num(d)?, num(l)?));
                }
                return Ok(true);
            }
            _ => return Ok(false),
        };
        if slot.is_some() {
            return Err(tr!("body.given_twice", key = key));
        }
        *slot = Some(num(value)?);
        Ok(true)
    }

    /// The fields fit each other and a cutting end that is `point` mm high (the height of a drill
    /// point, a ball or a corner). A field that alone would check nothing is refused, so that the
    /// user does not take it for a check.
    pub fn check(&self, point: f64) -> Result<(), String> {
        if self.shank.is_some() && self.flute.is_none() {
            return Err(t("body.shank_needs_flute_cutting").into());
        }
        if self.stickout.is_some() == self.holder.is_empty() {
            return Err(t("body.stickout_holder_given_together").into());
        }
        let bottom = self.flute.unwrap_or(point);
        if bottom < point - 1e-9 {
            return Err(tr!("body.flute_less_height_cutting", point = f3(point)));
        }
        if self.stickout.is_some_and(|s| s < bottom - 1e-9) {
            return Err(t("body.stickout_less_cutting_length").into());
        }
        Ok(())
    }

    /// The cylinders to check, for a cutter of radius `cutter` (the shank's when it gives none).
    pub fn parts(&self, cutter: f64) -> Vec<Part> {
        let mut out = Vec::new();
        if let Some(up) = self.flute {
            let radius = self.shank.map_or(cutter, |d| d / 2.0);
            out.push(Part {
                what: "shank",
                radius,
                up,
            });
        }
        if let Some(mut up) = self.stickout {
            for &(d, length) in &self.holder {
                out.push(Part {
                    what: "holder",
                    radius: d / 2.0,
                    up,
                });
                up += length;
            }
            out.extend(self.nose.map(|d| Part {
                what: "nose",
                radius: d / 2.0,
                up,
            }));
        }
        out
    }
}
