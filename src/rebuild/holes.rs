//! Drilled holes and countersinks: a drill or a cone that goes straight down. Pecks at one place
//! are one hole. Provenance: our own code.

use serde::Serialize;

use super::path::{P, dist};
use super::{Role, role};
use crate::Config;
use crate::dexel::Dexel;
use crate::interp::Program;
use crate::sim::{TOUCH_MM, start};
use crate::tools::{Shape, Tool};

/// A round hole with a conical bottom (mm).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Hole {
    pub centre: P,
    pub diameter: f64,
    /// The included angle of the bottom (degrees).
    pub point_angle: f64,
    /// Z of the point.
    pub tip: f64,
    /// Z where the full diameter starts; a countersink has it over the stock top.
    pub shoulder: f64,
    pub tool: u32,
    /// The program line of the deepest plunge.
    pub line: usize,
}

impl Hole {
    fn new(tool: &Tool, angle: f64, to: [f64; 3], line: usize) -> Hole {
        Hole {
            centre: [to[0], to[1]],
            diameter: tool.diameter,
            point_angle: angle,
            tip: to[2],
            shoulder: to[2] + tool.radius() / (angle.to_radians() / 2.0).tan(),
            tool: tool.number,
            line,
        }
    }

    /// Z of the hole's surface at the distance `d` from its axis.
    pub fn surface(&self, d: f64) -> Option<f64> {
        let r = self.diameter / 2.0;
        (d <= r).then_some(self.tip + (self.shoulder - self.tip) * d / r)
    }

    /// Another hole on the same axis cuts all of this one.
    fn within(&self, o: &Hole) -> bool {
        dist(self.centre, o.centre) < 1e-3
            && self.diameter <= o.diameter + 1e-9
            && self.tip >= o.tip - 1e-9
            && o.surface(self.diameter / 2.0)
                .is_none_or(|z| self.shoulder >= z - 1e-9)
    }

    /// The columns of the grid under the hole, with the hole's surface there.
    pub fn columns(&self, d: &Dexel) -> Vec<(usize, f64)> {
        let r = self.diameter / 2.0;
        let at = |v: f64, origin: f64, n: usize| {
            ((v - origin) / d.cell).floor().clamp(0.0, n as f64) as usize
        };
        let [x, y] = self.centre;
        let mut out = Vec::new();
        for j in at(y - r, d.y0, d.ny)..(at(y + r, d.y0, d.ny) + 1).min(d.ny) {
            for i in at(x - r, d.x0, d.nx)..(at(x + r, d.x0, d.nx) + 1).min(d.nx) {
                let c = d.centre(i, j);
                if let Some(z) = self.surface(dist([c.0, c.1], self.centre)) {
                    out.push((j * d.nx + i, z.max(d.bottom)));
                }
            }
        }
        out
    }
}

/// The holes that cut something that the flat tools (`mill`) leave.
pub fn find(prog: &Program, cfg: &Config, mill: &Dexel) -> Vec<Hole> {
    let mut all: Vec<Hole> = Vec::new();
    for m in &prog.moves {
        let Some(tool) = prog.tool_of(m, &cfg.tools) else {
            continue;
        };
        let from = start(m, mill.top);
        let (Shape::Drill(angle) | Shape::Chamfer(angle, _)) = tool.shape else {
            continue;
        };
        if !matches!(role(tool, from, m.to), Role::Hole) || m.to[2] >= mill.top {
            continue;
        }
        let new = Hole::new(tool, angle, m.to, m.line);
        if all.iter().any(|h| new.within(h)) {
            continue;
        }
        all.retain(|h| !h.within(&new));
        all.push(new);
    }
    all.retain(|h| {
        h.columns(mill)
            .iter()
            .any(|&(k, z)| z < mill.h[k] - TOUCH_MM)
    });
    all
}
