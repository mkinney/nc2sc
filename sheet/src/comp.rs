//! The path of the middle of the kerf: the programmed moves with G41/G42 applied. Each line and arc
//! is moved to its side; an outside corner gets an arc round the corner, an inside corner is cut
//! back to where the two moved elements cross, and a corner with no such point is an error.
//! Provenance: cutter radius compensation as the public RS-274/NGC text (NIST RS274NGC v3,
//! appendix on cutter radius compensation) describes its result; our own code.

use crate::geom::{Elem, P, add, cross, dist, dot, left, mul, seg_cross};
use crate::read::{Comp, Item};

/// Turns smaller than this (radians) are taken as smooth.
const SMOOTH: f64 = 1e-3;

/// A move of the middle of the kerf.
#[derive(Debug, Clone, PartialEq)]
pub struct Path {
    pub line: usize,
    pub rapid: bool,
    pub pts: Vec<P>,
    pub comp: Option<Comp>,
}

/// The program's items with each move as the path of the middle of the kerf, its arcs as chords
/// within `chord` of them (mm). The issues are `(line, text)`, each an error.
pub fn apply(items: &[Item], chord: f64) -> (Vec<Option<Path>>, Vec<(usize, String)>) {
    let mut bad = Vec::new();
    // One entry for each item; `None` for the ones that are no move.
    let mut out: Vec<Option<Path>> = Vec::with_capacity(items.len());
    let mut elems: Vec<Option<Elem>> = Vec::with_capacity(items.len());
    for it in items {
        match it {
            Item::Move {
                line,
                rapid,
                elem,
                comp,
            } => {
                out.push(Some(Path {
                    line: *line,
                    rapid: *rapid,
                    pts: elem.points(chord),
                    comp: *comp,
                }));
                elems.push(Some(*elem));
            }
            _ => {
                out.push(None);
                elems.push(None);
            }
        }
    }
    let moves: Vec<usize> = (0..out.len()).filter(|i| out[*i].is_some()).collect();
    let comp_of = |out: &[Option<Path>], i: usize| out[i].as_ref().and_then(|p| p.comp);
    // The head came to item `b` from a place that is not known: it did not go on from item `a`.
    let jumped = |a: usize, b: usize| items[a..b].iter().any(|it| matches!(it, Item::Jump { .. }));
    let mut k = 0;
    while k < moves.len() {
        let Some(c) = comp_of(&out, moves[k]) else {
            k += 1;
            continue;
        };
        let same = 1 + moves[k..]
            .windows(2)
            .take_while(|w| {
                comp_of(&out, w[1]).is_some_and(|d| d.id == c.id) && !jumped(w[0], w[1])
            })
            .count();
        let run = &moves[k..k + same];
        if let Err(e) = offset_run(&mut out, &elems, run, c.by, chord) {
            bad.push(e);
        }
        k += same;
        // The move after G40 starts where the offset path ended, if the head is still there.
        if k < moves.len() && !jumped(moves[k - 1], moves[k]) {
            let end = run
                .last()
                .and_then(|i| out[*i].as_ref())
                .and_then(|p| p.pts.last().copied());
            if let (Some(end), Some(next)) = (end, out[moves[k]].as_mut()) {
                if matches!(elems[moves[k]], Some(Elem::Arc { .. })) {
                    bad.push((
                        next.line,
                        "the first move after G40 (or a new G41 or G42) is an arc: the control needs a line".into(),
                    ));
                }
                next.pts[0] = end;
            }
        }
    }
    (out, bad)
}

fn offset_run(
    out: &mut [Option<Path>],
    elems: &[Option<Elem>],
    run: &[usize],
    by: f64,
    chord: f64,
) -> Result<(), (usize, String)> {
    let line = |i: usize| out[i].as_ref().map_or(0, |p| p.line);
    let mut polys: Vec<Vec<P>> = Vec::with_capacity(run.len());
    for (n, &i) in run.iter().enumerate() {
        let Some(e) = elems[i] else { continue };
        if n == 0 {
            // The first move goes from the plain path to a place beside its end.
            let Elem::Line { a, b } = e else {
                return Err((
                    line(i),
                    "the first move with G41 or G42 on is an arc: the control needs a line".into(),
                ));
            };
            if dist(a, b) < by.abs() - 1e-9 {
                return Err((
                    line(i),
                    format!(
                        "the first move with G41 or G42 on is {:.3} mm long, less than the offset ({:.3} mm)",
                        dist(a, b),
                        by.abs()
                    ),
                ));
            }
            polys.push(vec![a, add(b, mul(left(e.tangents()[0]), by))]);
            continue;
        }
        let Some(moved) = e.offset(by) else {
            return Err((
                line(i),
                format!(
                    "an arc of a radius under the offset ({:.3} mm): the kerf cuts into the edge",
                    by.abs()
                ),
            ));
        };
        polys.push(moved.points(chord));
    }
    for n in 1..polys.len() {
        let (Some(e0), Some(e1)) = (elems[run[n - 1]], elems[run[n]]) else {
            continue;
        };
        let (d0, d1) = (e0.tangents()[1], e1.tangents()[0]);
        let turn = cross(d0, d1).atan2(dot(d0, d1));
        if turn.abs() < SMOOTH {
            if let (Some(p), Some(q)) = (polys[n - 1].last().copied(), polys[n].first().copied())
                && dist(p, q) > 1e-9
            {
                polys[n].insert(0, p);
            }
        } else if turn * by < 0.0 {
            // Outside corner: round it.
            let round = Elem::Arc {
                c: e1.start(),
                r0: by.abs(),
                r1: by.abs(),
                a0: {
                    let v = mul(left(d0), by);
                    v[1].atan2(v[0])
                },
                sweep: turn,
            };
            let mut pts = round.points(chord);
            pts.append(&mut polys[n]);
            polys[n] = pts;
        } else {
            let (a, b) = (&polys[n - 1], &polys[n]);
            let Some((i, j, p)) = meet(a, b) else {
                return Err((
                    line(run[n]),
                    "the kerf does not fit in this inside corner: the control stops here, or the kerf cuts into the edge".into(),
                ));
            };
            let tail: Vec<P> = std::iter::once(p)
                .chain(b[j + 1..].iter().copied())
                .collect();
            polys[n] = tail;
            polys[n - 1].truncate(i + 1);
            polys[n - 1].push(p);
        }
    }
    for (&i, pts) in run.iter().zip(polys) {
        if let Some(p) = out[i].as_mut() {
            p.pts = pts;
        }
    }
    Ok(())
}

/// Where the end of `a` first crosses the start of `b`: the segments of both, and the point.
fn meet(a: &[P], b: &[P]) -> Option<(usize, usize, P)> {
    for i in (0..a.len() - 1).rev() {
        for j in 0..b.len() - 1 {
            if let Some(p) = seg_cross(a[i], a[i + 1], b[j], b[j + 1]) {
                return Some((i, j, p));
            }
        }
    }
    None
}
