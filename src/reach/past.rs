//! The positions past a limit of the machine (#18). Provenance: our own checks.

use std::collections::BTreeMap;

use super::NOISE_MM;
use crate::travel::{Machine, Travel};

/// A position past a limit of the machine: the worst of its line and axis.
#[derive(Debug, Clone, Copy)]
pub(super) struct Past {
    pub by: f64,
    pub at: f64,
    pub limit: f64,
}

/// Keeps the position when it is past a limit, the worst of its line and axis.
pub(super) fn past(
    outside: &mut BTreeMap<usize, [Option<Past>; 3]>,
    travel: &Travel,
    line: usize,
    axis: usize,
    at: f64,
) {
    if let Some(p) = excess(travel, axis, at) {
        let worst = &mut outside.entry(line).or_default()[axis];
        if worst.is_none_or(|w| p.by > w.by) {
            *worst = Some(p);
        }
    }
}

/// How far a machine position is past a limit, if it is by more than the noise.
pub(super) fn excess(travel: &Travel, axis: usize, at: f64) -> Option<Past> {
    let Machine::Limits { min, max } = travel.machine() else {
        return None;
    };
    let limit = if at < min[axis] { min[axis] } else { max[axis] };
    let by = (min[axis] - at).max(at - max[axis]);
    (by > NOISE_MM).then_some(Past { by, at, limit })
}
