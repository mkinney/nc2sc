//! The toolpath as SolidCraft sketch wires: the program's operations (a tool change or an
//! `(OPERATION: ...)` comment starts one), and per operation one sketch of feed moves and one of
//! rapids, each a set of 3D polylines in world coordinates. A polyline is written as a curve drawn
//! through its points: `fit` has them again, as the control points of a spline of degree 1.
//! SolidCraft draws a wire without `fit` as a projected reference, in its one colour for these.
//! A sketch holds at most 20,000 wires and 1,000,000 points (`pts` and `fit` together), a drawn
//! wire at most 500 points (SolidCraft v0.67 `crates/sketch` `wire.rs` and `link.rs` limits); a
//! longer polyline gets more wires, a larger operation more sketches.
//! Provenance: our own code; the sketch wire format is SolidCraft's (MIT OR Apache-2.0).

use gcode_sim::catalog::t;
use gcode_sim::interp::{Move, MoveKind, Program};
pub use gcode_sim::operations::Operation;

use crate::Refusal;
use crate::json::Writer;
use crate::limits::MAX_OPERATIONS;

const WIRE_MAX_PTS: usize = 500;
const SKETCH_MAX_WIRES: usize = 20_000;
const SKETCH_MAX_PTS: usize = 1_000_000;
/// Rapids are red; feeds take a colour per tool, in the order the tools first cut. The colour is the
/// sketch's own, which its drawn curves take: the one of a wire is for brush strokes only.
const RAPID_RGB: [u8; 3] = [214, 48, 39];
const FEED_RGB: [[u8; 3]; 10] = [
    [31, 119, 180],
    [44, 160, 44],
    [148, 103, 189],
    [255, 127, 14],
    [23, 190, 207],
    [140, 86, 75],
    [227, 119, 194],
    [188, 189, 34],
    [23, 55, 94],
    [0, 110, 90],
];

/// Splits the moves into operations. Returns them and whether more than [`MAX_OPERATIONS`]
/// were found (the moves after the last one kept are in it).
pub fn operations(text: &str, prog: &Program) -> (Vec<Operation>, bool) {
    gcode_sim::operations::operations(text, prog, MAX_OPERATIONS)
}

/// Feature ids, given out in order.
#[derive(Debug)]
pub struct Ids {
    pub next: u64,
}

impl Ids {
    pub fn take(&mut self) -> u64 {
        self.next += 1;
        self.next - 1
    }
}

/// Writes sketches of one operation's moves of one kind, opening a new sketch at the limits.
struct Sketches<'a, 'h> {
    w: &'a mut Writer<'h>,
    ids: &'a mut Ids,
    name: String,
    rgb: [u8; 3],
    made: Vec<u64>,
    /// Wires and points of the open sketch, if one is open.
    open: Option<(usize, usize)>,
}

impl Sketches<'_, '_> {
    fn wire(&mut self, pts: &[[f64; 3]]) -> Result<(), Refusal> {
        if pts.len() < 2 {
            return Ok(());
        }
        let full = self
            .open
            .is_none_or(|(n, p)| n >= SKETCH_MAX_WIRES || p + 2 * pts.len() > SKETCH_MAX_PTS);
        if full {
            self.close()?;
            let id = self.ids.take();
            let part = self.made.len() + 1;
            let name = if part == 1 {
                self.name.clone()
            } else {
                format!("{} ({part})", self.name)
            };
            self.w.raw(",{\"id\":")?;
            self.w.int(id)?;
            self.w.raw(",\"name\":")?;
            self.w.string(&name)?;
            let [r, g, b] = self.rgb;
            self.w.raw(
                ",\"suppressed\":false,\"type\":\"sketch\",\"plane\":{\"type\":\"origin\",\"name\":\"XY\"},\
                 \"sketch\":{\"points\":[],\"curves\":[],\"constraints\":[],",
            )?;
            self.w.raw(&format!(
                "\"view\":{{\"three_d\":true,\"color\":[{r},{g},{b}]}},\"wires\":["
            ))?;
            self.made.push(id);
            self.open = Some((0, 0));
        }
        let (n, p) = self.open.unwrap_or((0, 0));
        self.w.raw(if n == 0 {
            "{\"id\":\"w"
        } else {
            ",{\"id\":\"w"
        })?;
        self.w.int(n as u64 + 1)?;
        self.w.raw("\",\"pts\":[")?;
        self.points(pts)?;
        self.w.raw("],\"fit\":[")?;
        self.points(pts)?;
        // Two points are a line; more need the degree, or SolidCraft takes a smooth spline.
        self.w.raw(if pts.len() == 2 {
            "]}"
        } else {
            "],\"control\":{\"degree\":1}}"
        })?;
        self.open = Some((n + 1, p + 2 * pts.len()));
        Ok(())
    }

    fn points(&mut self, pts: &[[f64; 3]]) -> Result<(), Refusal> {
        for (k, q) in pts.iter().enumerate() {
            self.w.raw(if k == 0 { "[" } else { ",[" })?;
            self.w.num(q[0])?;
            self.w.raw(",")?;
            self.w.num(q[1])?;
            self.w.raw(",")?;
            self.w.num(q[2])?;
            self.w.raw("]")?;
        }
        Ok(())
    }

    fn close(&mut self) -> Result<(), Refusal> {
        if self.open.take().is_some() {
            self.w.raw("]}}")?;
        }
        Ok(())
    }
}

/// Where a move starts: an X or Y that is not known is the end's, a Z that is not known is the
/// stock top or the end's, the higher (as the simulation takes it).
pub fn start(m: &Move, top: f64) -> [f64; 3] {
    [
        m.from[0].unwrap_or(m.to[0]),
        m.from[1].unwrap_or(m.to[1]),
        m.from[2].unwrap_or(top.max(m.to[2])),
    ]
}

/// The kinds of move, their word in sketch names, and the colour of their wires.
fn kinds(tool_colour: [u8; 3]) -> [(MoveKind, &'static str, [u8; 3]); 2] {
    [
        (MoveKind::Feed, t("convert.toolpath.feed"), tool_colour),
        (MoveKind::Rapid, t("convert.toolpath.rapid"), RAPID_RGB),
    ]
}

/// Writes the sketches of operation `op` (number `index`, from 1), each as `,{feature}`, and
/// returns their feature ids. `colour` is the index of its tool's colour.
pub fn write_operation(
    w: &mut Writer<'_>,
    ids: &mut Ids,
    moves: &[Move],
    op: &Operation,
    index: usize,
    colour: usize,
    top: f64,
) -> Result<Vec<u64>, Refusal> {
    let mut made = Vec::new();
    let tool = op.tool.map_or(String::new(), |t| format!(" T{t}"));
    let mut pts: Vec<[f64; 3]> = Vec::new();
    for (kind, word, rgb) in kinds(FEED_RGB[colour % FEED_RGB.len()]) {
        let mut s = Sketches {
            name: format!("{index}. {} - {word}{tool}", op.name),
            w: &mut *w,
            ids: &mut *ids,
            rgb,
            made: Vec::new(),
            open: None,
        };
        pts.clear();
        for m in &moves[op.moves.clone()] {
            if m.kind != kind {
                s.wire(&pts)?;
                pts.clear();
                continue;
            }
            let from = start(m, top);
            if pts.last() != Some(&from) {
                s.wire(&pts)?;
                pts.clear();
                pts.push(from);
            }
            if pts.last() != Some(&m.to) {
                pts.push(m.to);
            }
            if pts.len() >= WIRE_MAX_PTS {
                s.wire(&pts)?;
                let last = pts[pts.len() - 1];
                pts.clear();
                pts.push(last);
            }
        }
        s.wire(&pts)?;
        s.close()?;
        made.extend(s.made);
    }
    Ok(made)
}
