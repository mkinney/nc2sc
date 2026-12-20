//! Taps (#54): a tap removes only the thread, and the thread is not shown. Each move of a tap is
//! checked against the stock as it is cut so far instead: a tap that stays in a hole that is
//! already cut is a warning, a tap that goes into uncut metal is an error. No evidence of a hole
//! is an error, never a pass. Provenance: our own checks; the tap drill comes from `threads.rs` or
//! the tool table.

use crate::dexel::Dexel;
use crate::sim::TOUCH_MM;
use crate::tools::{Shape, Tool};

/// What one move of a tap does.
#[derive(Debug, Clone, PartialEq)]
pub enum Tap {
    /// It touches no metal.
    Clear,
    /// It cuts the thread of a hole that is already cut (`down`: on its way into the hole). This
    /// is a cut: the spindle must turn and the move must not be a rapid.
    Thread { down: bool },
    /// It goes into uncut metal, or the grid cannot tell: an error, with the reason.
    Metal(String),
    /// It feeds down below the stock top and no metal is within its diameter: it cuts no thread.
    NoThread(String),
}

/// A cylinder of `diameter` (mm) down to the tip: how the tap is checked.
fn cylinder(tool: &Tool, diameter: f64) -> Tool {
    Tool {
        number: tool.number,
        shape: Shape::Flat,
        diameter,
        origin: String::new(),
        assumed: None,
    }
}

/// Checks one move of `tool`, a tap whose tap drill is `drill` (mm), from `from` to `to`.
///
/// Only a move straight up the tap's own axis is its way out of the hole: it is not checked for
/// uncut metal, only whether it cuts the thread. Any other move that is not straight down (to the
/// side, or up and to the side) must touch no metal within the tap's full diameter.
///
/// A move straight down is the tap going into its hole. The tap is taken as a cylinder of the tap
/// drill's diameter down to its tip. Its chamfered lead is not modelled, so a hole whose cone ends
/// above the tip is an error: this errs on the safe side. The hole must be cut at each grid column
/// whose centre is within the tap drill's radius less one grid cell. Walls are placed to within
/// half a cell, so a hole of the tap drill's size always passes. A hole up to one cell smaller in
/// radius can pass too: the grid cannot tell. When no column centre lies within that radius, the
/// grid cannot tell at all: an error.
pub fn check(dex: &mut Dexel, tool: &Tool, drill: f64, from: [f64; 3], to: [f64; 3]) -> Tap {
    let side = (to[0] - from[0]).hypot(to[1] - from[1]) > 1e-9;
    let dz = to[2] - from[2];
    if !side && dz.abs() <= TOUCH_MM || from[2].min(to[2]) >= dex.top {
        return Tap::Clear;
    }
    let n = tool.number;
    let full = cylinder(tool, tool.diameter);
    let coarse = |dex: &Dexel, r: f64| {
        dex.too_coarse(from, to, r).then(|| {
            format!(
                "the grid ({:.3} mm) is too coarse to tell: no column centre is within {r:.3} mm of the tap's axis; use a finer resolution",
                dex.cell
            )
        })
    };
    if side {
        let cut = dex.probe(&full, from, to);
        if cut.depth > TOUCH_MM {
            let why = "it moves to the side through uncut metal, or through the thread it cut";
            return Tap::Metal(text(n, drill, why, cut.depth, cut.at));
        }
        return match coarse(dex, full.radius()) {
            Some(why) => Tap::Metal(format!("T{n} (a tap) moves to the side: {why}")),
            None => Tap::Clear,
        };
    }
    let thread = dex.probe(&full, from, to).depth > TOUCH_MM;
    if dz > 0.0 {
        return if thread {
            Tap::Thread { down: false }
        } else {
            Tap::Clear
        };
    }
    let core = cylinder(tool, (drill - 2.0 * dex.cell).max(dex.cell));
    let cut = dex.probe(&core, from, to);
    if cut.depth > TOUCH_MM {
        let why = match dex.top_at(to[0], to[1]) {
            Some(h) if h > to[2] + TOUCH_MM => "the hole is missing or not as deep as the tap",
            _ => "the hole is smaller than the tap drill",
        };
        return Tap::Metal(text(n, drill, why, cut.depth, cut.at));
    }
    if let Some(why) = coarse(dex, core.radius()) {
        return Tap::Metal(format!(
            "T{n} (a tap, tap drill {drill:.3} mm): no evidence of a hole: {why}"
        ));
    }
    if thread {
        return Tap::Thread { down: true };
    }
    let why = coarse(dex, full.radius()).unwrap_or_else(|| {
        "the hole is larger than the tap, or there is no stock around it".into()
    });
    Tap::NoThread(format!(
        "T{n} (a tap, {:.3} mm) goes down to Z{:.3} with no metal within its diameter, so it cuts no thread: {why}",
        tool.diameter, to[2]
    ))
}

fn text(n: u32, drill: f64, why: &str, depth: f64, at: [f64; 3]) -> String {
    format!(
        "T{n} (a tap, tap drill {drill:.3} mm) goes into uncut metal: {why}. Up to {depth:.3} mm of metal at X{:.3} Y{:.3} Z{:.3} (mm)",
        at[0], at[1], at[2]
    )
}
