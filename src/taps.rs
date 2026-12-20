//! Taps (#54): a tap removes only the thread, and the thread is not shown. Each move of a tap is
//! checked against the stock as it is cut so far instead: a tap that stays in a hole that is
//! already cut is a warning, a tap that goes into uncut metal is an error. Provenance: our own
//! checks; the tap drill comes from `threads.rs` or the tool table.

use crate::dexel::Dexel;
use crate::sim::TOUCH_MM;
use crate::tools::{Shape, Tool};

/// Checks one move of `tool`, a tap whose tap drill is `drill` (mm), and says why it goes into
/// uncut metal, or `None` when it does not.
///
/// The tap is taken as a cylinder of the tap drill's diameter down to its tip. Its chamfered lead
/// is not modelled, so a hole whose cone ends above the tip is an error: this errs on the safe
/// side. The hole must be cut at each grid column whose centre is within the tap drill's radius
/// less one grid cell. Walls are placed to within half a cell, so a hole of the tap drill's size
/// always passes. A hole up to one cell smaller in radius can pass too: the grid cannot tell.
pub fn check(
    dex: &mut Dexel,
    tool: &Tool,
    drill: f64,
    from: [f64; 3],
    to: [f64; 3],
) -> Option<String> {
    let core = Tool {
        number: tool.number,
        shape: Shape::Flat,
        diameter: (drill - 2.0 * dex.cell).max(dex.cell),
        origin: String::new(),
        assumed: None,
    };
    let cut = dex.probe(&core, from, to);
    if cut.depth <= TOUCH_MM {
        return None;
    }
    let why = match dex.top_at(to[0], to[1]) {
        Some(h) if h > to[2] + TOUCH_MM => "the hole is missing or not as deep as the tap",
        _ => "the hole is smaller than the tap drill",
    };
    Some(format!(
        "T{} (a tap, tap drill {drill:.3} mm) goes into uncut metal: {why}. Up to {:.3} mm of metal at X{:.3} Y{:.3} Z{:.3} (mm)",
        tool.number, cut.depth, cut.at[0], cut.at[1], cut.at[2]
    ))
}
