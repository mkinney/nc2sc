//! The cuts of a program: each run from cutting on to cutting off, as the path of the middle of
//! the kerf. Reports moves that cut when they must not, and moves that do not cut.
//! Provenance: our own code.

use gcode_sim::catalog::t;
use gcode_sim::issue::{Issue, Severity};

use crate::comp::Path;
use crate::geom::{Elem, P, area, dist, seg_dist};
use crate::read::{Item, Values};
use crate::trail::Trail;
use crate::travel::Dry;

/// One cut.
#[derive(Debug, Clone, PartialEq)]
pub struct Cut {
    /// Where the cutting goes on and off (program lines).
    pub lines: [usize; 2],
    /// The kerf width (mm).
    pub kerf: f64,
    /// The path of the middle of the kerf; the first point is the pierce.
    pub pts: Vec<P>,
    /// For each segment of the path, the offset in force (0 without G41 or G42).
    pub by: Vec<f64>,
    pub values: Values,
    /// For each stop of the program in the cut, the number of points before it.
    pub stops: Vec<usize>,
    /// The number of the point where each move of the program ends.
    pub ends: Vec<usize>,
}

impl Cut {
    pub fn length(&self) -> f64 {
        self.pts.windows(2).map(|w| dist(w[0], w[1])).sum()
    }

    /// The way along the path to its point number `n` (mm).
    pub fn way(&self, n: usize) -> f64 {
        let pts = &self.pts[..n.min(self.pts.len())];
        pts.windows(2).map(|w| dist(w[0], w[1])).sum()
    }

    /// The path goes round an area, not out and back on itself.
    pub fn encloses(&self) -> bool {
        area(&self.pts).abs() > self.kerf * self.kerf
    }

    /// Where an end of it comes to within a kerf of its path, it goes round much less than the whole
    /// path does, on a short way: a lead that ends beside a side, not an outline that closes (#155).
    pub fn only_a_lead_closes(&self) -> bool {
        let t = Trail::new(&self.pts);
        let near = t.end_returns(3.0 * self.kerf);
        let loops = near.filter(|r| r.gap <= self.kerf);
        let largest = loops.max_by(|a, b| a.area.total_cmp(&b.area));
        largest.is_some_and(|r| area(&self.pts).abs() > 4.0 * r.area && t.length() > 3.0 * r.way)
    }

    /// Its last point is its first, to within a quarter of the kerf.
    pub fn ends_at_start(&self) -> bool {
        matches!((self.pts.first(), self.pts.last()), (Some(a), Some(b)) if dist(*a, *b) <= self.kerf / 4.0)
    }

    /// Any part of it has the kerf offset on.
    pub fn offset(&self) -> bool {
        self.by.iter().any(|b| *b != 0.0)
    }

    /// How near an end of the cut comes to the rest of it: the distance, and the way along the
    /// path between the two places. Only places more than three kerfs along the path away count.
    pub fn closest_return(&self) -> Option<(f64, f64)> {
        let mut rev = self.pts.clone();
        rev.reverse();
        [&self.pts, &rev]
            .into_iter()
            .filter_map(|p| {
                let from = *p.first()?;
                let (mut along, mut best) = (0.0, None::<(f64, f64)>);
                for w in p.windows(2) {
                    if along > 3.0 * self.kerf {
                        let d = seg_dist(from, w[0], w[1]);
                        if best.is_none_or(|b| d < b.0) {
                            best = Some((d, along));
                        }
                    }
                    along += dist(w[0], w[1]);
                }
                best
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
    }

    /// How far its nearer end stops from its path, when a piece was meant to come out: at most five
    /// kerfs, and that is little for the way between the two places.
    pub fn stops_short(&self) -> Option<f64> {
        let near = |(d, along): &(f64, f64)| *d <= 5.0 * self.kerf && *d < 0.25 * along;
        self.closest_return().filter(near).map(|(d, _)| d)
    }
}

fn error(line: usize, rule: &'static str, text: String) -> Issue {
    Issue {
        line,
        severity: Severity::Error,
        rule,
        text,
    }
}

/// Puts the moves of the kerf's middle into cuts, and the feed moves with the cutting off into runs.
pub fn cuts(
    items: &[Item],
    paths: &[Option<Path>],
    issues: &mut Vec<Issue>,
) -> (Vec<Cut>, Vec<Dry>) {
    let mut out = Vec::new();
    let mut open: Option<Cut> = None;
    let mut at: Option<P> = None;
    let mut runs: Vec<Dry> = Vec::new();
    let mut dry: Option<Dry> = None;
    // The cut that ended where the head still is.
    let mut left: Option<usize> = None;
    let mut no_kerf = false;
    for (it, path) in items.iter().zip(paths) {
        match (it, path) {
            (
                Item::Move {
                    line, rapid, elem, ..
                },
                Some(p),
            ) => {
                let (Some(first), Some(last)) = (p.pts.first(), p.pts.last()) else {
                    continue;
                };
                at = Some(*last);
                let Some(cut) = &mut open else {
                    if *rapid {
                        runs.extend(dry.take());
                        left = None;
                    } else {
                        let d = dry.get_or_insert(Dry {
                            lines: [*line; 2],
                            moves: 0,
                            arc: false,
                            beside: [left, None],
                        });
                        d.lines[1] = *line;
                        d.moves += 1;
                        d.arc |= matches!(elem, Elem::Arc { .. });
                    }
                    continue;
                };
                if *rapid {
                    let text = t("sheet.cuts.rapid_cutting_cuts_rapid").into();
                    issues.push(error(*line, "rapid-with-head-on", text));
                }
                let by = p.comp.map_or(0.0, |c| c.by);
                if cut.pts.is_empty() {
                    cut.pts.push(*first);
                }
                for q in &p.pts {
                    if cut.pts.last().is_some_and(|l| dist(*l, *q) > 1e-9) {
                        cut.pts.push(*q);
                        cut.by.push(by);
                    }
                }
                cut.ends.push(cut.pts.len() - 1);
            }
            (
                Item::On {
                    line,
                    at: known,
                    kerf,
                    values,
                },
                _,
            ) => {
                if let Some(mut d) = dry.take() {
                    d.beside[1] = Some(out.len());
                    runs.push(d);
                }
                if kerf.is_none() && !no_kerf {
                    no_kerf = true;
                    let text = t("sheet.cuts.kerf_width_not_known");
                    issues.push(error(*line, "no-kerf", text.into()));
                }
                open = Some(Cut {
                    lines: [*line, *line],
                    kerf: kerf.unwrap_or(0.0),
                    // The place on the kerf's path wins over the programmed one.
                    pts: known.map(|k| at.unwrap_or(k)).into_iter().collect(),
                    by: Vec::new(),
                    values: values.clone(),
                    stops: Vec::new(),
                    ends: Vec::new(),
                });
            }
            (Item::Jump { to }, _) => {
                runs.extend(dry.take());
                left = None;
                at = Some(*to);
            }
            (Item::Stop, _) => {
                if let Some(c) = &mut open {
                    c.stops.push(c.pts.len());
                }
            }
            (Item::Off { line }, _) => {
                if let Some(mut c) = open.take() {
                    c.lines[1] = *line;
                    left = Some(out.len());
                    out.push(c);
                }
            }
            _ => {}
        }
    }
    runs.extend(dry.take());
    // A program that ends with the cutting on (an error of the reader) has one more cut.
    if let Some(mut c) = open {
        c.lines[1] = items.iter().map(line_of).max().unwrap_or(c.lines[0]);
        out.push(c);
    }
    (out, runs)
}

fn line_of(i: &Item) -> usize {
    match i {
        Item::Move { line, .. } | Item::On { line, .. } | Item::Off { line } => *line,
        Item::Jump { .. } | Item::Stop => 0,
    }
}
