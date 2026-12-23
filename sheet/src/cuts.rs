//! The cuts of a program: each run from cutting on to cutting off, as the path of the middle of
//! the kerf. Reports moves that cut when they must not, and moves that do not cut.
//! Provenance: our own code.

use gcode_sim::catalog::{t, tr};
use gcode_sim::issue::{Issue, Severity};

use crate::comp::Path;
use crate::geom::{P, area, dist, seg_dist};
use crate::read::{Item, Values};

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
}

fn error(line: usize, rule: &'static str, text: String) -> Issue {
    Issue {
        line,
        severity: Severity::Error,
        rule,
        text,
    }
}

/// The lines `first` to `last`, as text.
fn span(first: usize, last: usize) -> String {
    if first == last {
        tr!("sheet.cuts.line", first = first)
    } else {
        tr!("sheet.cuts.lines", first = first, last = last)
    }
}

/// Puts the moves of the kerf's middle into cuts.
pub fn cuts(items: &[Item], paths: &[Option<Path>], issues: &mut Vec<Issue>) -> Vec<Cut> {
    let mut out = Vec::new();
    let mut open: Option<Cut> = None;
    let mut at: Option<P> = None;
    // The feed moves in a row with the cutting off, first and last line.
    let mut dry: Option<(usize, usize)> = None;
    let mut no_kerf = false;
    let end_dry = |dry: &mut Option<(usize, usize)>, issues: &mut Vec<Issue>| {
        if let Some((a, b)) = dry.take() {
            let text = tr!("sheet.cuts.feed_moves_cutting_off", lines = span(a, b));
            issues.push(error(a, "feed-with-head-off", text));
        }
    };
    for (it, path) in items.iter().zip(paths) {
        match (it, path) {
            (Item::Move { line, rapid, .. }, Some(p)) => {
                let (Some(first), Some(last)) = (p.pts.first(), p.pts.last()) else {
                    continue;
                };
                at = Some(*last);
                let Some(cut) = &mut open else {
                    if *rapid {
                        end_dry(&mut dry, issues);
                    } else {
                        dry = Some((dry.map_or(*line, |d| d.0), *line));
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
                end_dry(&mut dry, issues);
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
                });
            }
            (Item::Jump { to }, _) => {
                end_dry(&mut dry, issues);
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
                    out.push(c);
                }
            }
            _ => {}
        }
    }
    end_dry(&mut dry, issues);
    // A program that ends with the cutting on (an error of the reader) has one more cut.
    if let Some(mut c) = open {
        c.lines[1] = items.iter().map(line_of).max().unwrap_or(c.lines[0]);
        out.push(c);
    }
    out
}

fn line_of(i: &Item) -> usize {
    match i {
        Item::Move { line, .. } | Item::On { line, .. } | Item::Off { line } => *line,
        Item::Jump { .. } | Item::Stop => 0,
    }
}
