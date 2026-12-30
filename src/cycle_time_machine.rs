//! The times of the machine for `cycle_time.rs`: what the user gives, and what is assumed (#21).
//! Provenance: our own code.

use serde::Serialize;

use crate::catalog::t;

/// The rapid rate of each axis (mm/min) when none is given. A round number of our own, from no
/// machine: the report says that it is assumed.
pub const ASSUMED_RAPID_MM_MIN: f64 = 10_000.0;
/// The seconds of a tool change when none are given; as [`ASSUMED_RAPID_MM_MIN`].
pub const ASSUMED_TOOL_CHANGE_S: f64 = 10.0;

/// What the user says about the machine; `None` takes the assumed number.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Machine {
    /// X, Y and Z (mm/min).
    pub rapid_mm_min: Option<[f64; 3]>,
    pub tool_change_s: Option<f64>,
}

impl Machine {
    /// Sets the rapid rate from `V` (every axis) or `X,Y,Z`, in mm/min.
    pub fn set_rapid(&mut self, text: &str) -> Result<(), String> {
        let v: Result<Vec<f64>, _> = text.split(',').map(|v| v.trim().parse::<f64>()).collect();
        let v = match v.as_deref() {
            Ok([v]) => [*v; 3],
            Ok([x, y, z]) => [*x, *y, *z],
            _ => return Err(t("cycle_time.give_one_rate").into()),
        };
        if !v.iter().all(|v| v.is_finite() && *v > 0.0) {
            return Err(t("cycle_time.rapid_above").into());
        }
        self.rapid_mm_min = Some(v);
        Ok(())
    }

    /// Sets the time of one tool change.
    pub fn set_tool_change(&mut self, seconds: f64) -> Result<(), String> {
        if !(seconds.is_finite() && seconds >= 0.0) {
            return Err(t("cycle_time.change_not_negative").into());
        }
        self.tool_change_s = Some(seconds);
        Ok(())
    }

    /// With the assumed numbers for what was not given.
    pub(crate) fn used(&self) -> MachineUsed {
        MachineUsed {
            rapid_mm_min: self.rapid_mm_min.unwrap_or([ASSUMED_RAPID_MM_MIN; 3]),
            rapid_assumed: self.rapid_mm_min.is_none(),
            tool_change_s: self.tool_change_s.unwrap_or(ASSUMED_TOOL_CHANGE_S),
            tool_change_assumed: self.tool_change_s.is_none(),
        }
    }
}

/// The machine times that the table was made with.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct MachineUsed {
    pub rapid_mm_min: [f64; 3],
    /// Not given by the user.
    pub rapid_assumed: bool,
    pub tool_change_s: f64,
    pub tool_change_assumed: bool,
}
