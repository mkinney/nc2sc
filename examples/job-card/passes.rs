//! Reads the program once more, move by move: the box that the cutter passes through, what each
//! tool does, the drilled holes, the level passes that cut nothing, and the tool length words.
//! Provenance: our own checks on gcode-sim's moves and nc-lint's blocks.

use std::collections::BTreeMap;

use gcode_sim::dexel::{Dexel, Stock};
use gcode_sim::dialect::Control;
use gcode_sim::interp::{MoveKind, Program};
use gcode_sim::issue::{Issue, Severity};
use gcode_sim::sim::TOUCH_MM;
use gcode_sim::tools::{Shape, Tool};
use gcode_sim::work::MAX_WORK;
use nc_lint::token::tokenize;

/// A level pass shorter than this (mm) is a link or a lead, not a wasted pass.
const MIN_PASS_MM: f64 = 20.0;

pub type Tools = BTreeMap<u32, Tool>;

/// The tools of the run: the table first, then the program's comments, as in gcode-sim.
pub fn tools(prog: &Program, table: &Tools) -> Tools {
    let mut all = prog.comment_tools.clone();
    all.extend(table.iter().map(|(n, t)| (*n, t.clone())));
    all
}

/// A first guess of the stock when nobody knows it (in the library, for nc2sc-convert too).
pub fn guess_stock(prog: &Program, tools: &Tools) -> Option<Stock> {
    gcode_sim::guess::guess_stock(prog, tools)
}

/// The findings of another control that this one does not have, or has with less weight: a warning
/// here must not hide an error there (#172).
pub fn only_there(here: &[Issue], there: Vec<Issue>) -> Vec<Issue> {
    let mut worst: BTreeMap<(usize, &str), Severity> = BTreeMap::new();
    for i in here {
        let s = worst.entry((i.line, i.rule)).or_insert(i.severity);
        *s = i.severity.min(*s);
    }
    let known = |i: &Issue| {
        worst
            .get(&(i.line, i.rule))
            .is_some_and(|s| *s <= i.severity)
    };
    let new = |i: &Issue| i.severity != Severity::Note && !known(i);
    there.into_iter().filter(new).collect()
}

/// What one tool does in the program.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Use {
    pub first_line: usize,
    pub deepest: f64,
    pub removed: f64,
}

/// A level pass at feed that removed nothing.
#[derive(Debug, Clone, PartialEq)]
pub struct AirPass {
    pub first_line: usize,
    pub last_line: usize,
    pub z: f64,
    pub length: f64,
}

/// A drilled hole: position, tool and the Z of the tip.
#[derive(Debug, Clone, PartialEq)]
pub struct Hole {
    pub at: [f64; 2],
    pub diameter: f64,
    pub tip: f64,
    /// Z where the hole has its full diameter.
    pub full: f64,
    pub line: usize,
}

#[derive(Debug, Clone, Default)]
pub struct Passes {
    pub uses: BTreeMap<u32, Use>,
    pub air: Vec<AirPass>,
    pub holes: Vec<Hole>,
}

/// Cuts the stock again and looks at each move, as far as gcode-sim's own cut may go: past that the
/// page has its error `too-much-work`.
pub fn passes(prog: &Program, tools: &Tools, dex: &mut Dexel) -> Passes {
    let mut out = Passes::default();
    // The open level pass and what it has removed so far.
    let mut open: Option<(AirPass, f64)> = None;
    for m in &prog.moves {
        if dex.work() > MAX_WORK {
            break;
        }
        let Some(t) = m.tool.and_then(|t| tools.get(&t)) else {
            continue;
        };
        let from = [
            m.from[0].unwrap_or(m.to[0]),
            m.from[1].unwrap_or(m.to[1]),
            m.from[2].unwrap_or(dex.top.max(m.to[2])),
        ];
        let cut = dex.sweep(t, from, m.to, m.line as u32);
        let u = out.uses.entry(t.number).or_insert(Use {
            first_line: m.line,
            deepest: f64::MAX,
            removed: 0.0,
        });
        u.removed += cut.volume;
        if cut.depth > TOUCH_MM {
            u.deepest = u.deepest.min(m.to[2]);
        }
        if let Shape::Drill(angle) = t.shape
            && m.kind == MoveKind::Feed
            && m.to[2] < from[2]
            && cut.depth > TOUCH_MM
        {
            add_hole(&mut out.holes, t, angle, m.to, m.line);
        }
        let length = (m.to[0] - from[0]).hypot(m.to[1] - from[1]);
        let level = m.kind == MoveKind::Feed && (from[2] - m.to[2]).abs() < 1e-6 && length > 0.0;
        match &mut open {
            Some((p, removed)) if level && (p.z - m.to[2]).abs() < 1e-6 => {
                p.last_line = m.line;
                p.length += length;
                *removed += cut.volume;
            }
            _ => {
                close(&mut out.air, open.take());
                if level {
                    let p = AirPass {
                        first_line: m.line,
                        last_line: m.line,
                        z: m.to[2],
                        length,
                    };
                    open = Some((p, cut.volume));
                }
            }
        }
    }
    close(&mut out.air, open);
    out
}

fn close(air: &mut Vec<AirPass>, pass: Option<(AirPass, f64)>) {
    if let Some((p, removed)) = pass
        && removed <= TOUCH_MM * p.length
        && p.length >= MIN_PASS_MM
    {
        air.push(p);
    }
}

/// Pecks go down at one place: they are one hole, as deep as the deepest.
fn add_hole(holes: &mut Vec<Hole>, t: &Tool, angle: f64, to: [f64; 3], line: usize) {
    let full = to[2] + t.radius() / (angle.to_radians() / 2.0).tan();
    let same = holes.iter_mut().find(|h| {
        (h.at[0] - to[0]).hypot(h.at[1] - to[1]) < 0.01 && (h.diameter - t.diameter).abs() < 1e-9
    });
    match same {
        Some(h) if to[2] < h.tip => (h.tip, h.full) = (to[2], full),
        Some(_) => {}
        None => holes.push(Hole {
            at: [to[0], to[1]],
            diameter: t.diameter,
            tip: to[2],
            full,
            line,
        }),
    }
}

/// Tool length words that do not fit the tool in the spindle: a G43 (G56 on Okuma) with an H that
/// is not the tool's number, and a tool that goes down in Z with no G43 after its M6. Some shops
/// use other H numbers on purpose, so this is a question to the reader, not an error.
pub fn length_words(text: &str, control: Control) -> Vec<(usize, String)> {
    let okuma = control == Control::Okuma;
    let (length, name) = if okuma { (560, "G56") } else { (430, "G43") };
    let mut out = Vec::new();
    let (mut selected, mut tool, mut waiting) = (None, None, false);
    // G15 H0 of Okuma: machine positions until the next G15.
    let mut machine_mode = false;
    // M6 of Okuma comes after the move and the length word of its block (ncfacts
    // `okuma-osp-p300`, M06): the new tool is in the spindle from the next block.
    let mut change_after = false;
    // The program was run, so each carriage return is beside an LF (`line_ends`). The tokenizer would
    // count LF CR as two lines (#140).
    for b in tokenize(&text.replace('\r', "")) {
        if std::mem::take(&mut change_after) {
            tool = selected;
            waiting = tool.is_some();
        }
        let h0 = b.word('H').is_some_and(|w| w.value == Some(0.0));
        if okuma && b.codes('G').any(|c| c.1 == 150) {
            machine_mode = h0;
        }
        if let Some(t) = b.word('T').and_then(|w| w.value) {
            selected = Some(t);
        }
        if b.codes('M').any(|c| c.1 == 60) {
            change_after = okuma;
            if !okuma {
                tool = selected;
                waiting = tool.is_some();
            }
        }
        let Some(t) = tool else { continue };
        if b.codes('G').any(|c| c.1 == length) {
            waiting = false;
            if let Some(h) = b.word('H').and_then(|w| w.value)
                && h != t
            {
                out.push((
                    b.line,
                    format!("T{t} is in the spindle, but {name} takes the length of tool H{h}"),
                ));
            }
        }
        // Machine positions; on Okuma that is H0 of G15 or, for one block, of G16, and G53
        // cancels the length offset.
        let one_block = okuma && b.codes('G').any(|c| c.1 == 160);
        let machine = if one_block { h0 } else { machine_mode }
            || b.codes('G').any(|c| match c.1 {
                280 | 530 => !okuma,
                g => g == 300,
            });
        if waiting && !machine && b.has('Z') {
            waiting = false;
            out.push((
                b.line,
                format!("T{t} moves in Z with no {name} after its tool change"),
            ));
        }
    }
    out
}
