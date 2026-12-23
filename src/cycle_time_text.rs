//! The cycle time (#21) as text for the command line. Provenance: our own code.

use std::fmt::Write as _;

use crate::cycle_time::{CycleTime, LONGEST, Split, What};

/// Most rows of a table that are printed; the report has them all.
const ROWS: usize = 40;

/// `12.3 s`, `4:05` (minutes and seconds) or `1:04:05`.
pub fn clock(seconds: f64) -> String {
    let tenths = (seconds * 10.0).round();
    if tenths < 600.0 {
        return format!("{:.1} s", tenths / 10.0);
    }
    let s = seconds.round() as u64;
    let (h, m, s) = (s / 3600, s / 60 % 60, s % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

fn row(out: &mut String, name: &str, t: &Split, shapeless: bool) {
    let name: String = name.chars().take(34).collect();
    let _ = write!(out, "  {name:<34}");
    let mut times = vec![t.total_s, t.cutting_s, t.air_s];
    if shapeless {
        times.push(t.feed_no_shape_s);
    }
    times.extend([t.rapid_s, t.tool_change_s, t.dwell_s]);
    for v in times {
        let _ = write!(out, " {:>9}", clock(v));
    }
    out.push('\n');
}

fn tool(t: Option<u32>) -> String {
    t.map_or("no tool yet".into(), |t| format!("T{t}"))
}

/// The tables, the longest stretches and what is assumed or left out.
pub fn text(t: &CycleTime) -> String {
    let mut out = String::new();
    let m = &t.machine;
    let said = |assumed| if assumed { "assumed" } else { "given" };
    let [x, y, z] = m.rapid_mm_min;
    let rate = if x == y && y == z {
        format!("{x}")
    } else {
        format!("X {x}, Y {y}, Z {z}")
    };
    let _ = writeln!(
        out,
        "estimated time: {}, with rapids at {rate} mm/min ({}, --rapid) and {} s for a tool change ({}, --tool-change)",
        clock(t.total.total_s),
        said(m.rapid_assumed),
        m.tool_change_s,
        said(m.tool_change_assumed)
    );
    let shapeless = t.total.feed_no_shape_s > 0.0;
    let _ = write!(out, "  {:<34}", "");
    let mut heads = vec!["total", "cutting", "air"];
    if shapeless {
        heads.push("no shape");
    }
    heads.extend(["rapid", "change", "dwell"]);
    for h in heads {
        let _ = write!(out, " {h:>9}");
    }
    out.push('\n');
    row(&mut out, "whole program", &t.total, shapeless);
    for r in t.by_tool.iter().take(ROWS) {
        row(&mut out, &tool(r.tool), &r.time, shapeless);
    }
    more(&mut out, t.by_tool.len(), "tools");
    out.push_str("by operation (its first line and its name):\n");
    for r in t.by_operation.iter().take(ROWS) {
        let name = format!("{} {}", r.first_line, r.name);
        row(&mut out, &name, &r.time, shapeless);
    }
    more(&mut out, t.by_operation.len(), "operations");
    let _ = writeln!(out, "the longest stretches (at most {LONGEST}):");
    for s in &t.longest {
        let lines = if s.first_line == s.last_line {
            format!("line {}", s.first_line)
        } else {
            format!("lines {} to {}", s.first_line, s.last_line)
        };
        let call = s.called_at.map_or(String::new(), |l| {
            format!(", in a subprogram called at line {l}")
        });
        let at = s.operation.as_deref().unwrap_or("");
        let _ = writeln!(
            out,
            "  {:>9} {}, {lines}{call}, {} ({at})",
            clock(s.seconds),
            What::name(s.what),
            tool(s.tool)
        );
    }
    out.push_str("what the times leave out or take for granted:\n");
    for n in &t.notes {
        let _ = writeln!(out, "  {n}");
    }
    out
}

fn more(out: &mut String, count: usize, what: &str) {
    if count > ROWS {
        let rest = count - ROWS;
        let _ = writeln!(out, "  and {rest} more {what}, in the JSON report");
    }
}

#[cfg(test)]
mod tests {
    use super::clock;

    #[test]
    fn times_are_short() {
        for (s, text) in [
            (0.0, "0.0 s"),
            (12.34, "12.3 s"),
            (59.94, "59.9 s"),
            (59.96, "1:00"),
            (245.4, "4:05"),
            (3599.6, "1:00:00"),
            (3845.0, "1:04:05"),
        ] {
            assert_eq!(clock(s), text);
        }
    }
}
