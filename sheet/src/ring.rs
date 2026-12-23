//! Whether a cut goes round an area and leaves the sheet on the way. The cut can have a lead-in and
//! a lead-out, so each place where the path comes back to itself counts, not only its ends.
//! Provenance: our own rule; the sweep is in trail.rs.

use crate::field::Sheet;
use crate::geom::P;
use crate::trail::Trail;

/// A part of the path that comes back to within `kerf` of its start, after more than three kerfs,
/// goes round an area and has a point off the sheet.
pub fn leaves_sheet(pts: &[P], kerf: f64, sheet: &Sheet) -> bool {
    let off = |p: P| (0..2).any(|i| p[i] < sheet.min[i] - 1e-6 || p[i] > sheet.max[i] + 1e-6);
    if pts.len() < 3 || !pts.iter().any(|p| off(*p)) {
        return false;
    }
    // How many points before each one are off the sheet.
    let mut outside = vec![0_usize];
    for (k, p) in pts.iter().enumerate() {
        outside.push(outside[k] + usize::from(off(*p)));
    }
    Trail::new(pts).any_return(kerf, 3.0 * kerf, |i, j, r| {
        let leaves = outside[j + 1] > outside[i + 1] || r.at.into_iter().any(off);
        // Out and back on the same line goes round nothing.
        leaves && r.area > 0.01 * kerf * kerf
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHEET: Sheet = Sheet {
        min: [0.0, 0.0],
        max: [50.0, 50.0],
    };

    #[test]
    fn a_ring_counts_only_where_it_leaves_the_sheet() {
        let ring = |right: f64, lead: P| {
            vec![
                lead,
                [20.0, 40.0],
                [right, 40.0],
                [right, 10.0],
                [10.0, 10.0],
                [10.0, 40.0],
                [20.0, 40.0],
                [25.0, 45.0],
            ]
        };
        assert!(leaves_sheet(&ring(55.0, [20.0, 45.0]), 1.0, &SHEET));
        assert!(!leaves_sheet(&ring(45.0, [20.0, 45.0]), 1.0, &SHEET));
        assert!(!leaves_sheet(&ring(45.0, [20.0, 55.0]), 1.0, &SHEET));
        let mut back = ring(55.0, [20.0, 45.0]);
        back.reverse();
        assert!(leaves_sheet(&back, 1.0, &SHEET));
    }

    #[test]
    fn a_path_out_and_back_is_no_ring() {
        let slot = [[20.0, 20.0], [60.0, 20.0], [20.0, 20.0]];
        assert!(!leaves_sheet(&slot, 1.0, &SHEET));
        // The leads cross, and the corner off the sheet is between them.
        let cross = [[20.0, 20.0], [60.0, 20.0], [60.0, 40.0], [30.0, 10.0]];
        assert!(leaves_sheet(&cross, 1.0, &SHEET));
    }
}
