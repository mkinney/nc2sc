//! What the page draws: the machined part as a triangle list with face normals, and the toolpath as
//! line segments, feeds first and rapids after them. All little-endian, ready for a vertex buffer.
//! Provenance: our own code.

use gcode_sim::interp::MoveKind;
use gcode_sim::mesh;
use gcode_sim::moves::Moves;
use nc2sc_convert::Cut;
use nc2sc_convert::limits::QUANT_MM;
use nc2sc_convert::toolpath::start;

/// Bytes of one vertex of [`part`]: X, Y, Z as `f32`, then the normal as three `i8` and a zero.
pub const PART_VERTEX: usize = 16;
/// Bytes of one vertex of [`path`]: X, Y, Z as `f32`.
pub const PATH_VERTEX: usize = 12;

fn push(out: &mut Vec<u8>, p: [f64; 3]) {
    for v in p {
        out.extend_from_slice(&(v as f32).to_le_bytes());
    }
}

/// The part: three vertices a triangle. Every face is square to an axis (a wall whose corner moves
/// 0.001 mm so that two columns do not share an edge nearly so), so its normal is along that axis.
pub fn part(cut: &Cut) -> Vec<u8> {
    let m = mesh::part(&cut.dexel, QUANT_MM);
    let mut out = Vec::with_capacity(m.t.len() * 3 * PART_VERTEX);
    for t in &m.t {
        let q = t.map(|i| m.v[i as usize]);
        let e = |b: usize| [0, 1, 2].map(|k| q[b][k] - q[0][k]);
        let (u, v) = (e(1), e(2));
        let n = [
            u[1] * v[2] - u[2] * v[1],
            u[2] * v[0] - u[0] * v[2],
            u[0] * v[1] - u[1] * v[0],
        ];
        let most = n.iter().fold(0.0, |m: f64, c| m.max(c.abs()));
        let unit = |c: f64| -> i8 {
            if c.abs() < most {
                0
            } else if c > 0.0 {
                127
            } else {
                -127
            }
        };
        let n = n.map(|c| unit(c).to_le_bytes()[0]);
        for p in q {
            push(&mut out, p);
            out.extend_from_slice(&[n[0], n[1], n[2], 0]);
        }
    }
    out
}

/// The toolpath: two vertices a move, in one walk over the moves of a program whose stock ends at `top`.
/// Returns the bytes and how many of the vertices are feeds.
pub fn path(moves: &Moves, top: f64) -> (Vec<u8>, usize) {
    let (mut out, mut rapids) = (Vec::new(), Vec::new());
    moves.each(&mut |_, m| {
        let of_kind = match m.kind {
            MoveKind::Feed => &mut out,
            MoveKind::Rapid => &mut rapids,
        };
        push(of_kind, start(m, top));
        push(of_kind, m.to);
        true
    });
    let feeds = out.len() / PATH_VERTEX;
    out.append(&mut rapids);
    (out, feeds)
}
