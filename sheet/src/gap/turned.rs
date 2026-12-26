//! A cut that comes back to its own path and goes on: the loop between can be gone round either way for
//! the same kerf (#188). Provenance: our own rule, elementary geometry.

use crate::geom::P;
use crate::trail::{Return, Trail};

/// Most loops that are turned, the longest ones first.
const LOOPS: usize = 4;

/// The path `pts` with a loop of it gone round the other way, for each loop that the path closes to
/// within half a kerf and after or before which it goes on for more than a kerf. The area in the loop is
/// `least` or more, the area of the part that came out: a small loop at a lip of a notch has its own slug,
/// and stays as it is.
/// The rules of gap.rs look at one run of the path between two near places. When a notch is cut first,
/// then the part round it, and the last side of the part goes on over the mouth, the piece in the notch
/// lies along two runs: the notch, and the end of the path. With the loop round the part turned, the two
/// follow each other.
pub fn turned(pts: &[P], kerf: f64, least: f64) -> Vec<Vec<P>> {
    let t = Trail::new(pts);
    let mut loops: Vec<Return> = Vec::new();
    let end = |r: &Return| r.from + r.way;
    t.any_return(
        0.5 * kerf,
        3.0 * kerf,
        |_, _| false,
        |_, _, r| {
            if r.area < least || r.from <= kerf && t.length() - end(&r) <= kerf {
                return false;
            }
            let same = |b: &Return| {
                (b.from - r.from).abs() <= 3.0 * kerf && (end(b) - end(&r)).abs() <= 3.0 * kerf
            };
            match loops.iter_mut().find(|b| same(b)) {
                Some(b) if r.gap < b.gap => *b = r,
                Some(_) => {}
                None => loops.push(r),
            }
            false
        },
    );
    loops.sort_by(|a, b| b.way.total_cmp(&a.way));
    loops.iter().take(LOOPS).map(|r| t.turned(r)).collect()
}
