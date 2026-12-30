//! The one-page summary of a program, and the index of a folder of them, as Markdown.
//! Provenance: our own code.

#[path = "text.rs"]
mod text;

use std::collections::BTreeMap;
use std::fmt::Write as _;

use gcode_sim::Report;
use gcode_sim::dexel::Stock;
use gcode_sim::issue::{Issue, Severity, Units};
use gcode_sim::tools::{Shape, Tool};

use crate::measure::Region;
use crate::passes::{Hole, Passes, Tools};
use text::{attribute, code, md_text};

/// At most this many rows of one table.
const ROWS: usize = 25;

/// At most this many findings of one rule; the others are one row with their lines.
const SAME: usize = 4;

/// Everything that the page shows.
pub struct Card {
    pub stem: String,
    pub title: String,
    pub report: Report,
    pub guessed_stock: bool,
    pub tools: Tools,
    pub passes: Passes,
    pub length_words: Vec<(usize, String)>,
    pub regions: Vec<Region>,
    /// The box of the part, and whether the program cut all of its outline.
    pub outline: Option<([f64; 2], [f64; 2], bool)>,
    pub offcuts: usize,
    pub part_volume: f64,
    /// Findings of another control that this control does not give.
    pub others: Vec<(String, Vec<Issue>)>,
}

/// A length in the unit of the program, with millimetres after an inch.
fn len(u: Option<Units>, mm: f64) -> String {
    // No "-0.00".
    let mm = if mm.abs() < 0.005 { 0.0 } else { mm };
    match u {
        Some(Units::Inch) => format!("{:.3} in ({mm:.2} mm)", mm / 25.4),
        _ => format!("{mm:.2} mm"),
    }
}

fn shape(u: Option<Units>, t: &Tool) -> String {
    let d = len(u, t.diameter);
    match t.shape {
        Shape::Flat => format!("flat end mill, {d}"),
        Shape::Ball => format!("ball end mill, {d}"),
        Shape::Bull(r) => format!("bull-nose end mill, {d}, corner {}", len(u, r)),
        Shape::Drill(a) if t.assumed.is_some() => {
            format!("drill, {d}, {a:.0} degree point (assumed)")
        }
        Shape::Drill(a) => format!("drill, {d}, {a:.0} degree point"),
        Shape::Chamfer(a, 0.0) => format!("chamfer mill, {d}, {a:.0} degrees"),
        Shape::Chamfer(a, tip) => {
            format!(
                "chamfer mill, {d}, {a:.0} degrees, flat tip {}",
                len(u, tip)
            )
        }
        Shape::Tap(p) => format!("tap, {d}, pitch {}", len(u, p)),
        Shape::ThreadMill(p) => format!("thread mill, {d}, pitch {}", len(u, p)),
    }
}

/// The run's own verdict against the model, with each thing that can fail it: an error in the
/// program fails it too, also within tolerance.
pub fn verdict(r: &Report) -> Option<String> {
    let d = r.deviation.as_ref()?;
    Some(format!(
        "{} at {} mm: worst over-cut {:.3} mm (line {}), worst material left {:.3} mm (line {}), worst stock never cut {:.3} mm, {} errors in the program",
        if r.pass { "PASS" } else { "FAIL" },
        d.tolerance_mm,
        d.max_overcut.amount_mm,
        d.max_overcut.line,
        d.max_undercut.amount_mm,
        d.max_undercut.line,
        d.max_stock_left_uncut.amount_mm,
        r.errors
    ))
}

impl Card {
    fn units(&self) -> Option<Units> {
        self.report.units
    }

    fn l(&self, mm: f64) -> String {
        len(self.units(), mm)
    }

    /// The findings worth a look: errors and warnings.
    pub fn findings(&self) -> Vec<&Issue> {
        let look = |i: &&Issue| i.severity != Severity::Note;
        self.report.issues.iter().filter(look).collect()
    }

    fn stock_size(&self) -> String {
        let s: &Stock = &self.report.stock_mm;
        let d = [0, 1, 2].map(|k| self.l(s.max[k] - s.min[k]));
        format!("{} x {} x {}", d[0], d[1], d[2])
    }

    fn part_size(&self) -> String {
        match &self.outline {
            Some((a, b, _)) => format!("{} x {}", self.l(b[0] - a[0]), self.l(b[1] - a[1])),
            None => "nothing left".into(),
        }
    }

    fn deepest(&self) -> Option<f64> {
        let used = self.passes.uses.values().map(|u| u.deepest);
        used.filter(|z| *z < f64::MAX).reduce(f64::min)
    }

    pub fn page(&self) -> String {
        let title = md_text(&self.title);
        let mut s = format!("# {title}\n\n![{title}]({}.png)\n\n", self.stem);
        let r = &self.report;
        let top = r.stock_mm.max[2];
        let unit = match r.units {
            Some(Units::Inch) => "inch",
            Some(Units::Mm) => "mm",
            None => "not known",
        };
        let offsets = md_text(&r.work_offsets.join(", "));
        let offsets = if offsets.is_empty() {
            "none named"
        } else {
            &offsets
        };
        let _ = writeln!(s, "| | |\n|---|---|\n| Program | {} |", code(&r.program));
        let _ = writeln!(
            s,
            "| Read as | {}, {unit}, work offset {offsets} |",
            r.control
        );
        let guess = if self.guessed_stock {
            " (a guess from the tool paths: check it)"
        } else {
            " (given)"
        };
        let _ = writeln!(s, "| Stock | {}{guess} |", self.stock_size());
        let b = &r.stock_mm;
        let _ = writeln!(
            s,
            "| Stock position | X {} to {}, Y {} to {}, top at Z {} |",
            self.l(b.min[0]),
            self.l(b.max[0]),
            self.l(b.min[1]),
            self.l(b.max[1]),
            self.l(top)
        );
        if let Some((_, _, free)) = self.outline {
            let how = if free {
                "the program cuts all of the outline"
            } else {
                "the program does not cut all of the outline: a side of the stock is a side of the part"
            };
            let _ = writeln!(s, "| Part, X x Y | {} ({how}) |", self.part_size());
        }
        let stock: f64 = (0..3).map(|k| b.max[k] - b.min[k]).product();
        let _ = writeln!(
            s,
            "| Metal | {:.1} cm3 of stock, {:.1} cm3 cut to chips, {:.1} cm3 in the part |",
            stock / 1000.0,
            r.run.removed_mm3 / 1000.0,
            self.part_volume / 1000.0
        );
        if let Some(v) = verdict(r) {
            let _ = writeln!(s, "| Against the model | {v} |");
        }
        if self.offcuts > 0 {
            let _ = writeln!(s, "| Offcuts | {} loose, not drawn |", self.offcuts);
        }
        self.floors(&mut s, top);
        self.holes(&mut s, top);
        self.tool_list(&mut s);
        self.look(&mut s);
        s
    }

    fn floors(&self, s: &mut String, top: f64) {
        let flat: Vec<&Region> = self.regions.iter().filter(|r| !r.through).collect();
        let _ = writeln!(s, "\n## Flat areas, from the top down\n");
        let _ = writeln!(
            s,
            "| Depth below the stock top | Size X x Y | Centre X, Y | Area | |\n|---|---|---|---|---|"
        );
        for r in flat.iter().take(ROWS) {
            let [w, h] = r.size();
            let [x, y] = r.centre();
            let size = match r.round {
                Some(d) => format!("round, diameter {}", self.l(d)),
                None => format!("{} x {}", self.l(w), self.l(h)),
            };
            let note = if r.cut { "cut" } else { "stock surface" };
            let _ = writeln!(
                s,
                "| {} | {size} | {}, {} | {:.0} mm2 | {note} |",
                self.l(top - r.z),
                self.l(x),
                self.l(y),
                r.area
            );
        }
        more(s, flat.len());
    }

    /// The drilled holes from the program's own numbers, then the openings measured on the part.
    fn holes(&self, s: &mut String, top: f64) {
        let bottom = self.report.stock_mm.min[2];
        let mut rows = Vec::new();
        for h in &self.passes.holes {
            let depth = if h.full <= bottom + 1e-6 {
                "through".to_string()
            } else {
                format!("{} to the tip", self.l(top - h.tip))
            };
            rows.push(format!(
                "| {} | {}, {} | {depth} | drilled, line {} |",
                self.l(h.diameter),
                self.l(h.at[0]),
                self.l(h.at[1]),
                h.line
            ));
        }
        let open = |r: &&Region| r.through && !r.at_edge && !self.is_drilled(r);
        for r in self.regions.iter().filter(open) {
            let [w, h] = r.size();
            let [x, y] = r.centre();
            let size = match r.round {
                Some(d) => self.l(d),
                None => format!("{} x {}, not round", self.l(w), self.l(h)),
            };
            rows.push(format!(
                "| {size} | {}, {} | through | milled, measured on the part |",
                self.l(x),
                self.l(y)
            ));
        }
        if rows.is_empty() {
            return;
        }
        let _ = writeln!(
            s,
            "\n## Holes and openings\n\n| Diameter | Centre X, Y | Depth | Found |\n|---|---|---|---|"
        );
        for row in rows.iter().take(ROWS) {
            let _ = writeln!(s, "{row}");
        }
        more(s, rows.len());
    }

    fn is_drilled(&self, r: &Region) -> bool {
        let near = |h: &Hole| {
            let c = r.centre();
            let tol = 4.0 * self.report.resolution_mm;
            (h.at[0] - c[0]).hypot(h.at[1] - c[1]) < tol
                && r.round.is_some_and(|d| (d - h.diameter).abs() < tol)
        };
        self.passes.holes.iter().any(near)
    }

    fn tool_list(&self, s: &mut String) {
        let _ = writeln!(
            s,
            "\n## Tools, in the order of use\n\n| Tool | Shape | Deepest cut (program Z) | Metal cut | First line |\n|---|---|---|---|---|"
        );
        let mut uses: Vec<_> = self.passes.uses.iter().collect();
        uses.sort_by_key(|(_, u)| u.first_line);
        for (n, u) in uses {
            let Some(t) = self.tools.get(n) else { continue };
            let z = if u.deepest < f64::MAX {
                self.l(u.deepest)
            } else {
                "cuts nothing".into()
            };
            let _ = writeln!(
                s,
                "| T{n} | {} | {z} | {:.2} cm3 | {} |",
                shape(self.units(), t),
                u.removed / 1000.0,
                u.first_line
            );
        }
    }

    fn look(&self, s: &mut String) {
        let _ = writeln!(s, "\n## Look at these before you run it\n");
        let found = self.findings();
        if found.is_empty() && self.length_words.is_empty() && self.passes.air.is_empty() {
            let _ = writeln!(s, "Nothing found. This is not a safety certificate.");
        } else {
            let _ = writeln!(s, "| Line | | What |\n|---|---|---|");
        }
        issue_rows(s, &found);
        for (n, text) in self.length_words.iter().take(ROWS) {
            let _ = writeln!(s, "| {n} | tool length | {} |", md_text(text));
        }
        for a in self.passes.air.iter().take(ROWS) {
            let _ = writeln!(
                s,
                "| {} to {} | cuts nothing | {} of feed at Z {} removes no metal: a wasted pass, or a spring pass |",
                a.first_line,
                a.last_line,
                self.l(a.length),
                self.l(a.z)
            );
        }
        for (name, issues) in &self.others {
            let _ = writeln!(s, "\n### Only on {name}\n");
            if issues.is_empty() {
                let _ = writeln!(s, "Nothing more than on {}.", self.report.control);
                continue;
            }
            let _ = writeln!(s, "| Line | | What |\n|---|---|---|");
            issue_rows(s, &issues.iter().collect::<Vec<_>>());
        }
    }

    /// One row of the index page.
    fn row(&self) -> String {
        let tools: Vec<String> = self.passes.uses.keys().map(|n| format!("T{n}")).collect();
        let found = self.findings().len() + self.length_words.len() + self.passes.air.len();
        let look = if found == 0 {
            "nothing found".to_string()
        } else {
            format!("**{found} to look at**")
        };
        let deep = self.deepest().map_or("-".into(), |z| self.l(z));
        format!(
            "| [<img src=\"{0}.png\" width=\"220\" alt=\"{7}\">]({0}.md) | [{1}]({0}.md)<br>{2} | {3} | {4}{5} | {6} | {deep} | {look} |",
            self.stem,
            md_text(&self.title),
            code(&self.report.program),
            self.part_size(),
            self.stock_size(),
            if self.guessed_stock { " (guess)" } else { "" },
            tools.join(", "),
            attribute(&self.title)
        )
    }
}

fn line(n: usize) -> String {
    if n == 0 { "all".into() } else { n.to_string() }
}

fn issue_rows(s: &mut String, issues: &[&Issue]) {
    let mut by_rule: BTreeMap<(Severity, &str), Vec<&Issue>> = BTreeMap::new();
    for i in issues {
        by_rule.entry((i.severity, i.rule)).or_default().push(i);
    }
    for ((severity, rule), same) in by_rule {
        let severity = format!("{severity:?}").to_lowercase();
        for i in same.iter().take(SAME) {
            let _ = writeln!(
                s,
                "| {} | {severity} | {} |",
                line(i.line),
                md_text(&i.text)
            );
        }
        if same.len() > SAME {
            let lines: Vec<String> = same[SAME..].iter().map(|i| line(i.line)).collect();
            let _ = writeln!(
                s,
                "| {} | {severity} | {} more of the same (`{rule}`) |",
                lines.join(", "),
                lines.len()
            );
        }
    }
}

fn more(s: &mut String, n: usize) {
    if n > ROWS {
        let _ = writeln!(s, "\n{} more are not listed.", n - ROWS);
    }
}

/// The index page of a folder of cards.
pub fn index(cards: &[Card]) -> String {
    let mut s = String::from(
        "# Job library\n\nMade by `job-card --jobs`. Select a picture for its page.\n\n| Part | Program | Part X x Y | Stock | Tools | Deepest Z | Check |\n|---|---|---|---|---|---|---|\n",
    );
    for c in cards {
        let _ = writeln!(s, "{}", c.row());
    }
    s
}
