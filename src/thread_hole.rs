//! The hole under a thread (#16): how wide it must be, and what is wrong with it; and how far a
//! helix turns in the metal around it.
//! Provenance: our own checks; the minor diameter of a 60 degree thread, D - 1.0825 P, is the basic
//! profile of ISO 68-1 and ASME B1.1 (public).

use std::f64::consts::TAU;

use crate::catalog;
use crate::catalog::{f3, tr};
use crate::dexel::{Cut, Dexel};
use crate::sim::TOUCH_MM;
use crate::threads::{SAME_AXIS_MM, Tapped};
use crate::tools::{Shape, Tool};

/// How far the thread of a 60 degree profile reaches in from the major diameter, in pitches.
pub(crate) const DEPTH_PER_PITCH: f64 = 0.541_266;

impl Tool {
    /// The pitch (mm) of a tap or a thread mill.
    pub fn pitch(&self) -> Option<f64> {
        match self.shape {
            Shape::Tap(p) | Shape::ThreadMill(p) => Some(p),
            _ => None,
        }
    }

    /// The radius (mm) inside the thread form: metal there is not cut by a thread's crest.
    pub fn core_radius(&self) -> f64 {
        self.radius() - DEPTH_PER_PITCH * self.pitch().unwrap_or(0.0)
    }

    /// A flat cylinder of this radius, for a look at the metal under the tool.
    fn cylinder(&self, radius: f64) -> Tool {
        Tool {
            shape: Shape::Flat,
            diameter: 2.0 * radius,
            ..self.clone()
        }
    }
}

pub(crate) fn meets(dex: &mut Dexel, tool: &Tool, radius: f64, [from, to]: [[f64; 3]; 2]) -> Cut {
    dex.meets(&tool.cylinder(radius), from, to)
}

pub(crate) fn metal_text(tool: &Tool, c: &Cut) -> String {
    tr!(
        "thread_hole.meets_metal_up_deep",
        tool = tool.number,
        depth = f3(c.depth),
        x = f3(c.at[0]),
        y = f3(c.at[1]),
        z = f3(c.at[2])
    )
}

/// How far (radians) a helix turns from where it first meets metal to where it last does. The turns
/// before and after that are in air and cut no thread; a gap between, as at a cross hole, counts.
#[derive(Debug, Default)]
pub(crate) struct Turn {
    metal: f64,
    /// Since the last metal.
    air: f64,
}

impl Turn {
    /// The next chord turns through `turn`, changes Z by `rise` and meets metal `depth` deep.
    pub(crate) fn chord(&mut self, turn: f64, rise: f64, depth: f64) {
        if depth > TOUCH_MM {
            // Of a chord through the top of the metal, only the part below it.
            let part = if rise > depth { depth / rise } else { 1.0 };
            self.metal += std::mem::take(&mut self.air) + turn * part;
        } else if self.metal > 0.0 {
            self.air += turn;
        }
    }

    /// A full turn, less what the thread of this pitch turns in a cut that is only a touch.
    pub(crate) fn is_full(&self, pitch: f64) -> bool {
        self.metal >= TAU * (1.0 - TOUCH_MM / pitch) - 1e-6
    }
}

/// A circle this small may hold no column of the grid, so it would look empty.
pub(crate) fn too_coarse(core: f64, dex: &Dexel) -> bool {
    core < dex.cell * std::f64::consts::FRAC_1_SQRT_2 * 1.001
}

pub(crate) fn coarse_text(tool: &Tool, dex: &Dexel) -> String {
    tr!(
        "thread_hole.grid_too_coarse_see",
        cell = dex.cell,
        number = tool.number
    )
}

/// Whether the hole under a tap takes its thread: cut at least as wide as the thread's minor
/// diameter down to the tap's bottom, the whole thread in the stock, with metal left for the thread.
pub(crate) fn hole_fits(
    t: &Tapped,
    tool: &Tool,
    dex: &mut Dexel,
    path: [[f64; 3]; 2],
    cuts: bool,
) -> Result<(), (&'static str, String)> {
    let core = tool.core_radius();
    if !cuts {
        let why = catalog::t("thread_hole.tap_meets_no_metal");
        return Err(("thread-no-metal", why.into()));
    }
    if too_coarse(core, dex) {
        return Err(("thread-hole", coarse_text(tool, dex)));
    }
    if !dex.holds(t.at, tool.radius()) {
        let why = catalog::t("thread_hole.thread_not_wholly_inside").to_string();
        return Err(("thread-hole", why));
    }
    let inner = meets(dex, tool, core, path);
    if inner.depth <= TOUCH_MM {
        return Ok(());
    }
    let bottom = t.bottom.max(dex.bottom);
    let axis = dex.column(t.at[0], t.at[1]);
    let why = match axis.map(|k| (dex.h[k], dex.line[k])) {
        Some((_, 0)) | None => catalog::t("thread_hole.no_hole_under_tap").to_string(),
        Some((z, _)) if z > bottom + TOUCH_MM => {
            tr!(
                "thread_hole.hole_goes_tap_too",
                z = f3(z),
                bottom = f3(bottom)
            )
        }
        Some(_) => tr!(
            "thread_hole.hole_not_cut_thread",
            minor = f3(2.0 * core),
            bottom = f3(bottom),
            left = f3(inner.at[2] + inner.depth)
        ),
    };
    Err(("thread-hole", why))
}

/// The way of a thread mill out of its hole: the axis of the thread, and how near the tool came to it.
#[derive(Debug)]
pub(crate) struct WayOut {
    pub(crate) centre: [f64; 2],
    near: f64,
}

impl WayOut {
    pub(crate) fn new(centre: [f64; 2], radius: f64) -> WayOut {
        WayOut {
            centre,
            near: radius,
        }
    }

    /// The tool goes to `to`. True when that is away from the axis again, so towards another wall.
    pub(crate) fn turns_back(&mut self, to: [f64; 3]) -> bool {
        let d = (to[0] - self.centre[0]).hypot(to[1] - self.centre[1]);
        self.near = self.near.min(d);
        d > self.near + SAME_AXIS_MM
    }
}
