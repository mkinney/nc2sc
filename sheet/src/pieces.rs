//! What is left of the sheet: the parts, the scrap that falls out of them, and the sheet itself
//! with its openings (the skeleton). A loose piece in an opening of the sheet is a part, a loose
//! piece in an opening of a part is scrap, one in an opening of scrap is a part again.
//! Provenance: our own code.

use gcode_sim::catalog::t;
use serde::Serialize;

use crate::field::Field;
use crate::geom::{P, inside};
use crate::join::Join;
use crate::outline::{Loop, loops};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Part,
    /// A piece that falls out of a part, for example out of a hole.
    Scrap,
    /// What still reaches the edge of the sheet.
    Sheet,
}

/// One piece of the cut sheet.
#[derive(Debug, Clone, Serialize)]
pub struct Piece {
    pub name: String,
    pub kind: Kind,
    /// The area, without its openings (mm2).
    pub area_mm2: f64,
    /// The corners of its box (mm).
    pub box_mm: [P; 2],
    /// The number of its openings.
    pub openings: usize,
    /// The cut that lets it go (from 1), when one does.
    pub freed_by_cut: Option<usize>,
    /// Its outer outline (mm), counterclockwise.
    #[serde(skip)]
    pub outer: Vec<P>,
    /// Its openings, clockwise.
    #[serde(skip)]
    pub holes: Vec<Vec<P>>,
    /// The piece in the point sets.
    #[serde(skip)]
    pub root: u32,
}

/// The pieces, parts first, and the number of slivers under `dust` (mm2) that are left out.
pub fn pieces(f: &Field, join: &mut Join, dust: f64) -> (Vec<Piece>, usize) {
    let mut found: Vec<(u32, Vec<Loop>)> = Vec::new();
    for l in loops(f) {
        let Some(root) = join.piece(f, l.from) else {
            continue;
        };
        match found.iter_mut().find(|(r, _)| *r == root) {
            Some((_, ls)) => ls.push(l),
            None => found.push((root, vec![l])),
        }
    }
    let mut out = Vec::new();
    let mut slivers = 0;
    for (root, mut ls) in found {
        // The outer outline has the largest area; the others are openings (below zero).
        ls.sort_by(|a, b| b.area.total_cmp(&a.area));
        let area: f64 = ls.iter().map(|l| l.area).sum();
        if area < dust {
            slivers += 1;
            continue;
        }
        let mut ls = ls.into_iter().map(|l| l.pts);
        let Some(outer) = ls.next() else { continue };
        let holes: Vec<Vec<P>> = ls.collect();
        let mut b = [[f64::MAX; 2], [f64::MIN; 2]];
        for p in &outer {
            for k in 0..2 {
                b[0][k] = b[0][k].min(p[k]);
                b[1][k] = b[1][k].max(p[k]);
            }
        }
        out.push(Piece {
            name: String::new(),
            kind: Kind::Sheet,
            area_mm2: area,
            box_mm: b,
            openings: holes.len(),
            freed_by_cut: None,
            outer,
            holes,
            root,
        });
    }
    let kinds: Vec<Kind> = out
        .iter()
        .map(|p| {
            if join.is_held(p.root) {
                return Kind::Sheet;
            }
            let at = p.outer[0];
            let round = out
                .iter()
                .flat_map(|q| &q.holes)
                .filter(|h| inside(at, h))
                .count();
            if round % 2 == 0 && round > 0 {
                Kind::Scrap
            } else {
                Kind::Part
            }
        })
        .collect();
    for (p, k) in out.iter_mut().zip(kinds) {
        p.kind = k;
    }
    name(&mut out);
    (out, slivers)
}

/// Puts the parts first and gives each piece its name.
pub fn name(out: &mut [Piece]) {
    out.sort_by_key(|p| p.kind);
    let mut count = [0; 3];
    for p in out {
        let (k, word) = match p.kind {
            Kind::Part => (0, t("sheet.pieces.part")),
            Kind::Scrap => (1, t("sheet.pieces.scrap")),
            Kind::Sheet => (2, t("sheet.pieces.sheet")),
        };
        count[k] += 1;
        p.name = format!("{word} {}", count[k]);
    }
}
