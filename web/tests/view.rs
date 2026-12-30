//! The geometry that the page draws: normals that point out of the part, and the order of the
//! toolpath. Provenance: our own code and program.

use gcode_sim::moves::Moves;
use nc2sc_convert::{Cut, MemoryHost, cut_with_moves, options};
use nc2sc_web::view::{self, PART_VERTEX, PATH_VERTEX};
use serde_json::json;

/// A 4 mm slot, 2 mm deep, across a 20 x 10 x 5 mm block, with its path.
fn slot() -> (Cut, (Vec<u8>, usize)) {
    let text = "G21 G90\nT1 M6\nS1000 M3\nG0 X-15. Y0. Z5.\nG1 Z-2. F100.\nG1 X15.\nG0 Z5.\nM30\n";
    let params =
        json!({"control": "linuxcnc", "stock": "20,10,5", "tools": "1 flat 4", "cell_mm": 0.5});
    let opts = options::parse(&params).unwrap();
    let (cut, moves) = cut_with_moves(text, "slot.nc", &opts, &mut MemoryHost::default()).unwrap();
    let path = view::path(&Moves::Again(&moves), cut.dexel.top);
    (cut, path)
}

fn floats(bytes: &[u8]) -> [f32; 3] {
    [0, 4, 8].map(|k| f32::from_le_bytes(bytes[k..k + 4].try_into().unwrap()))
}

#[test]
fn the_part_is_closed_and_its_normals_point_out() {
    let done = slot().0;
    let part = view::part(&done);
    assert_eq!(part.len() % (3 * PART_VERTEX), 0);
    // The divergence theorem: the faces enclose the stock less what was removed, and only when
    // every normal agrees with the order of its corners.
    let mut volume = 0.0;
    for t in part.chunks(3 * PART_VERTEX) {
        let [a, b, c] = [0, 1, 2].map(|k| floats(&t[k * PART_VERTEX..]).map(f64::from));
        let n = [12, 13, 14].map(|k| f64::from(i8::from_le_bytes([t[k]])) / 127.0);
        let e = |p: [f64; 3]| [0, 1, 2].map(|k| p[k] - a[k]);
        let (u, v) = (e(b), e(c));
        let cross = [
            u[1] * v[2] - u[2] * v[1],
            u[2] * v[0] - u[0] * v[2],
            u[0] * v[1] - u[1] * v[0],
        ];
        let dot = |p: [f64; 3], q: [f64; 3]| p[0] * q[0] + p[1] * q[1] + p[2] * q[2];
        let area = dot(cross, n) / 2.0;
        assert!(area > 0.0, "the normal {n:?} points in");
        volume += dot(a, n) * area / 3.0;
    }
    let left = 20.0 * 10.0 * 5.0 - 20.0 * 4.0 * 2.0;
    assert!((volume - left).abs() < 1e-3, "{volume} mm3, not {left}");
}

#[test]
fn the_path_has_the_feeds_first() {
    let (path, feeds) = slot().1;
    assert_eq!(path.len() % (2 * PATH_VERTEX), 0);
    assert_eq!(feeds, 4, "two feed moves");
    assert_eq!(floats(&path[PATH_VERTEX..]), [-15.0, 0.0, -2.0]);
    assert_eq!(floats(&path[3 * PATH_VERTEX..]), [15.0, 0.0, -2.0]);
}
