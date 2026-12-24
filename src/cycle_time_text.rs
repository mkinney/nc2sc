//! The cycle time (#21) as text for the command line. Provenance: our own code.

use std::fmt::Write as _;

use crate::catalog::{t, tr};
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

fn tool(number: Option<u32>) -> String {
    number.map_or(t("cycle_time_text.no_tool_yet").into(), |t| format!("T{t}"))
}

/// The tables, the longest stretches and what is assumed or left out.
pub fn text(time: &CycleTime) -> String {
    let mut out = String::new();
    let m = &time.machine;
    let said = |assumed| {
        if assumed {
            t("cycle_time_text.assumed")
        } else {
            t("cycle_time_text.given")
        }
    };
    let [x, y, z] = m.rapid_mm_min;
    let rate = if x == y && y == z {
        format!("{x}")
    } else {
        format!("X {x}, Y {y}, Z {z}")
    };
    let line = tr!(
        "cycle_time_text.estimated",
        total = clock(time.total.total_s),
        rate = rate,
        rapid_from = said(m.rapid_assumed),
        change = m.tool_change_s,
        change_from = said(m.tool_change_assumed),
    );
    let _ = writeln!(out, "{line}");
    let shapeless = time.total.feed_no_shape_s > 0.0;
    let _ = write!(out, "  {:<34}", "");
    let mut heads = vec![
        t("cycle_time_text.total"),
        t("cycle_time_text.cutting"),
        t("cycle_time_text.air"),
    ];
    if shapeless {
        heads.push(t("cycle_time_text.no_shape"));
    }
    heads.extend([
        t("cycle_time_text.rapid"),
        t("cycle_time_text.change"),
        t("cycle_time_text.dwell"),
    ]);
    for h in heads {
        let _ = write!(out, " {h:>9}");
    }
    out.push('\n');
    row(
        &mut out,
        t("cycle_time_text.whole_program"),
        &time.total,
        shapeless,
    );
    for r in time.by_tool.iter().take(ROWS) {
        row(&mut out, &tool(r.tool), &r.time, shapeless);
    }
    more(&mut out, time.by_tool.len(), |n| {
        tr!("cycle_time_text.more_tools", count = n)
    });
    let _ = writeln!(out, "{}", t("cycle_time_text.by_operation"));
    for r in time.by_operation.iter().take(ROWS) {
        let name = format!("{} {}", r.first_line, r.name);
        row(&mut out, &name, &r.time, shapeless);
    }
    more(&mut out, time.by_operation.len(), |n| {
        tr!("cycle_time_text.more_operations", count = n)
    });
    let _ = writeln!(out, "{}", tr!("cycle_time_text.longest", count = LONGEST));
    for s in &time.longest {
        let lines = if s.first_line == s.last_line {
            tr!("cycle_time_text.line", line = s.first_line)
        } else {
            tr!(
                "cycle_time_text.lines",
                first = s.first_line,
                last = s.last_line
            )
        };
        let call = s.called_at.map_or(String::new(), |l| {
            tr!("cycle_time_text.called_at", line = l)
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
    let _ = writeln!(out, "{}", t("cycle_time_text.left_out"));
    for n in &time.notes {
        let _ = writeln!(out, "  {n}");
    }
    out
}

fn more(out: &mut String, count: usize, say: impl Fn(usize) -> String) {
    if count > ROWS {
        let _ = writeln!(out, "  {}", say(count - ROWS));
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
