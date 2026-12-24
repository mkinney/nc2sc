//! The travel of the machine (#18): programs just inside and just outside, with and without the
//! machine position of the work offset. The programs and the travels are made up for the tests.

mod common;

use common::config;
use gcode_sim::Outcome;
use gcode_sim::issue::Severity;
use gcode_sim::travel::Travel;

const HEAD: &str = "G21 G90 G17 G54\nT1 M6\nS5000 M3\n";
/// 700 x 400 x 500 mm, machine zero at the high end of each axis.
const LIMITS: &str = "-700,-400,-500,0,0,0";

fn travel(travel: &str, offsets: &[&str], lengths: &[&str]) -> Option<Travel> {
    let own = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    Travel::parse(Some(travel), &own(offsets), &own(lengths)).unwrap()
}

fn run_on(control: &str, body: &str, travel: Option<Travel>) -> Outcome {
    let mut cfg = config(control);
    cfg.travel = travel;
    gcode_sim::run(&format!("{HEAD}{body}M30\n"), "t.nc", None, &cfg).unwrap()
}

fn run(body: &str, travel: Option<Travel>) -> Outcome {
    run_on("linuxcnc", body, travel)
}

/// The travel findings that are not notes, as (rule, line). Any of them that is an error must
/// fail the run.
fn found(o: &Outcome) -> Vec<(&'static str, usize)> {
    let of_travel = o
        .report
        .issues
        .iter()
        .filter(|i| i.rule.starts_with("travel") && i.severity != Severity::Note);
    let failed = of_travel.clone().any(|i| i.severity == Severity::Error);
    assert_eq!(o.report.pass, !failed, "{:?}", o.report.issues);
    of_travel.map(|i| (i.rule, i.line)).collect()
}

fn said(o: &Outcome, rule: &str) -> String {
    let mut texts = o.report.issues.iter().filter(|i| i.rule == rule);
    texts.next().map(|i| i.text.clone()).unwrap_or_default()
}

#[test]
fn without_a_travel_nothing_is_checked_or_reported() {
    let o = run("G0 X5000. Y5000.\nG0 Z5.\n", None);
    assert_eq!(found(&o), []);
    let json = serde_json::to_value(&o.report).unwrap();
    assert!(json.get("travel").is_none());
}

#[test]
fn by_size_the_extent_must_fit_the_travel() {
    let size = || travel("700,400,500", &[], &[]);
    // The first move is before Z is known, and it counts.
    let o = run("G0 X-300. Y-200.\nG0 Z5.\nG0 X400. Y200.\n", size());
    assert_eq!(found(&o), []);
    assert!(said(&o, "travel-size-only").contains("X in G54, Y in G54, Z in G54"));
    let o = run("G0 X-300. Y-200.\nG0 Z5.\nG0 X400.01 Y200.\n", size());
    assert_eq!(found(&o), [("travel", 6)]);
    let text = said(&o, "travel");
    assert!(
        text.contains("-300.000 (line 4) to 400.010 (line 6)"),
        "{text}"
    );
    // An inch program: 27.5 in is 698.5 mm, 27.6 in is 701.04 mm.
    assert_eq!(found(&run("G20\nG0 X0 Y0\nG0 Z1.\nG0 X27.5\n", size())), []);
    let o = run("G20\nG0 X0 Y0\nG0 Z1.\nG0 X27.6\n", size());
    assert_eq!(found(&o), [("travel", 7)]);
    // The widest part of an arc counts, not only its ends.
    let arc = "G0 X-200. Y0\nG0 Z5.\nG2 X-200. Y0 I200. J0 F500\nG0 X-200.\n";
    assert_eq!(found(&run(arc, travel("401,401,500", &[], &[]))), []);
    let o = run(arc, travel("399,401,500", &[], &[]));
    assert_eq!(found(&o), [("travel", 6)]);
}

#[test]
fn by_size_each_work_offset_and_each_tool_length_is_apart() {
    // 600 mm between two fixtures' numbers says nothing: each offset has its own zero.
    let two = "G0 X-300. Y0\nG0 Z5.\nG55\nG0 X300. Y0\n";
    assert_eq!(found(&run(two, travel("500,400,500", &[], &[]))), []);
    // The same numbers in one offset are too far apart.
    let one = "G0 X-300. Y0\nG0 Z5.\nG0 X300. Y0\n";
    let o = run(one, travel("500,400,500", &[], &[]));
    assert_eq!(found(&o), [("travel", 6)]);
    // Two tools reach 60 mm apart with 50 mm of travel: their lengths may differ.
    let z = "G0 X0 Y0\nG0 Z5.\nT5 M6\nG0 Z65.\n";
    assert_eq!(found(&run(z, travel("500,400,50", &[], &[]))), []);
    let z = "G0 X0 Y0\nG0 Z5.\nG0 Z65.\n";
    let o = run(z, travel("500,400,50", &[], &[]));
    assert_eq!(found(&o), [("travel", 6)]);
}

#[test]
fn with_the_work_offset_each_move_is_checked() {
    let on = || travel(LIMITS, &["G54=-350,-200,-450"], &["T1=100"]);
    let inside = "G0 X350. Y200.\nG0 Z5.\nG0 X-350. Y-200.\nG0 Z350.\n";
    let o = run(inside, on());
    assert_eq!(found(&o), []);
    assert_eq!(said(&o, "travel-size-only"), "");
    let report = o.report.travel.unwrap();
    assert!(report.extents_mm.iter().all(|e| e.checked == "position"));
    assert_eq!(report.lines_outside, 0);
    let x = &report.extents_mm[0];
    assert_eq!((x.axis, x.span.min, x.span.max), ("X", -350.0, 350.0));
    assert_eq!((x.span.min_line, x.span.max_line), (6, 4));

    let outside = "G0 X350.01 Y200.\nG0 Z5.\nG0 X-350.02 Y-201.\nG0 X0 Y0\nG0 Z350.01\n";
    let o = run(outside, on());
    assert_eq!(found(&o), [("travel", 4), ("travel", 6), ("travel", 8)]);
    let line_6 = o.report.issues.iter().find(|i| i.line == 6).unwrap();
    let want = "X goes to -700.020, 0.020 mm past the limit -700.000; Y goes to -401.000, 1.000 mm past the limit -400.000";
    assert!(line_6.text.contains(want), "{}", line_6.text);
    assert_eq!(o.report.travel.unwrap().lines_outside, 3);
}

#[test]
fn a_position_belongs_to_the_work_offset_it_was_written_in() {
    let on = || travel(LIMITS, &["G54=-600,-200", "G55=-100,-200"], &[]);
    // X500 is good in G54 (-100). After G55 the tool is still there: no block has moved X.
    let stays = "G0 X500. Y0\nG0 Z5.\nG55\nG0 Y10.\n";
    assert_eq!(found(&run(stays, on())), []);
    // The same number, written again after G55, is 400 mm past the limit.
    let moves = "G0 X500. Y0\nG0 Z5.\nG55\nG0 X500.\n";
    assert_eq!(found(&run(moves, on())), [("travel", 7)]);
    // In a cycle too.
    let cycle = "G0 X500. Y0\nG0 Z5.\nG55\nG81 X500. Y0 Z1. R2. F100\nG80\n";
    assert_eq!(found(&run(cycle, on())), [("travel", 7)]);
    // An incremental move goes on from the position before: -100 + 90, then + 20.
    let steps = "G0 X500. Y0\nG0 Z5.\nG55 G91\nG0 X90.\nG0 X20.\n";
    assert_eq!(found(&run(steps, on())), [("travel", 8)]);
}

#[test]
fn what_is_not_given_is_an_error_not_a_pass() {
    let body = "G0 X0 Y0\nG0 Z5.\nG55\nG0 X0 Y0\n";
    let o = run(body, travel(LIMITS, &["G54=-350,-200"], &[]));
    assert_eq!(found(&o), [("travel-work-offset", 7)]);
    // Z needs the length of each tool.
    let body = "G0 X0 Y0\nG0 Z5.\nT5 M6\nG0 Z5.\n";
    let on = |lengths| travel(LIMITS, &["G54=-350,-200,-450"], lengths);
    assert_eq!(found(&run(body, on(&["T1=100", "T5=80"]))), []);
    let o = run(body, on(&["T1=100"]));
    assert_eq!(found(&o), [("travel-tool-length", 7)]);
    // Without a Z in the offset, Z is compared by size, and a note says so.
    let o = run(body, travel(LIMITS, &["G54=-350,-200"], &[]));
    assert_eq!(found(&o), []);
    assert!(said(&o, "travel-size-only").ends_with(": Z in G54"));
}

#[test]
fn a_g53_position_is_checked_as_it_is() {
    let body = |z: &str| format!("G0 X0 Y0\nG0 Z5.\nG53 G0 Z{z}\nG53 G0 X-700. Y0.\n");
    let on = || travel(LIMITS, &["G54=-350,-200"], &[]);
    assert_eq!(found(&run(&body("0."), on())), []);
    assert_eq!(found(&run(&body("0.5"), on())), [("travel", 6)]);
    // The limits alone are enough for it; the lengths are not, and that is said.
    let o = run(&body("0.5"), travel(LIMITS, &[], &[]));
    assert_eq!(found(&o), [("travel", 6)]);
    let o = run(&body("0.5"), travel("700,400,500", &[], &[]));
    assert_eq!(found(&o), [("travel-g53", 6)]);
}

#[test]
fn extended_work_offsets_have_their_own_names() {
    let on = |name: &str| travel(LIMITS, &["G54=-350,-200", &format!("{name}=-10,-200")], &[]);
    let body = |code: &str| format!("G0 X0. Y0.\nG0 Z5.\n{code}\nG0 X20. Y0.\n");
    for (control, code) in [
        ("fanuc", "G54.1 P3"),
        ("fanuc", "G54 P3"),
        ("centroid", "G54 P3"),
        ("linuxcnc", "G59.1"),
    ] {
        let o = run_on(control, &body(code), on(code));
        assert_eq!(found(&o), [("travel", 7)], "{control} {code}");
        let o = run_on(
            control,
            &body(code),
            travel(LIMITS, &["G54=-350,-200"], &[]),
        );
        assert_eq!(found(&o), [("travel-work-offset", 7)], "{control} {code}");
    }
    // The P of a dwell is not taken as a work offset, and the block is refused: it can be either.
    let o = run_on("fanuc", &body("G54 G4 P3"), on("G55"));
    assert_eq!(found(&o), [("travel-work-offset", 6)]);
    assert_eq!(o.report.work_offsets, ["G54"]);
}

#[test]
fn an_arc_across_two_work_offsets_is_refused() {
    let on = || travel("0,0,0,100,100,100", &["G54=0,30", "G55=80,30"], &[]);
    let arc_error = |body: &str, t| {
        let o = run(body, t);
        assert_eq!(o.report.pass, said(&o, "arc").is_empty());
        said(&o, "arc")
    };
    // On the machine this arc starts at X0, not at X80, and goes down to Y-15.
    let body = "G0 X0 Y0 Z5\nG55\nG3 X10 Y0 R45 F100\n";
    assert!(arc_error(body, on()).contains("X of another work offset"));
    // The offsets by size only: the distance between them is not known at all.
    assert!(!arc_error(body, travel("100,100,100", &[], &[])).is_empty());
    // A Z that is left from the other offset does not hurt an arc that does not name Z.
    let placed = "G0 X0 Y0 Z5\nG55\nG0 X0 Y0\nG3 X10 Y0 R45 F100\n";
    assert_eq!(arc_error(placed, on()), "");
    let helix = "G0 X0 Y0 Z5\nG55\nG0 X0 Y0\nG3 X10 Y0 Z4 R45 F100\n";
    assert!(arc_error(helix, on()).contains("Z of another work offset"));
    // An incremental arc goes on from where the tool is.
    let steps = "G0 X0 Y0 Z5\nG55 G91\nG3 X10 Y0 R45 F100\n";
    assert_eq!(arc_error(steps, on()), "");
    // Without a travel too: the shape of the arc is not known (#141).
    assert!(arc_error(body, None).contains("X of another work offset"));
    assert_eq!(arc_error(placed, None), "");
    assert_eq!(arc_error(steps, None), "");
}

#[test]
fn a_cycle_returns_to_the_level_of_the_work_offset_it_started_in() {
    let on = |g54: &str, g55: &str| {
        let (a, b) = (format!("G54=0,0,{g54}"), format!("G55=0,0,{g55}"));
        travel("0,0,0,100,100,100", &[&a, &b], &["T1=10"])
    };
    // Z10 in G54 is 90 on the machine. The cycle in G55 returns there, and 20 more is 110.
    let cycle = |g: &str, r: &str, up: &str| {
        format!("G0 X0 Y0 Z10\nG55\n{g} G81 X1 Z1 R{r} F100\nG80\nG91 G0 Z{up}\n")
    };
    for control in ["linuxcnc", "fanuc"] {
        let g98 = |up: &str| run_on(control, &cycle("G98", "2.", up), on("70", "0"));
        assert_eq!(found_travel(&g98("20.")), [8], "{control}");
        assert_eq!(found_travel(&g98("10.")), NONE, "{control}");
        // G99 stays at R: 12 on the machine.
        let o = run_on(control, &cycle("G99", "2.", "20."), on("70", "0"));
        assert_eq!(found_travel(&o), NONE, "{control}");
    }
    // The higher of the two levels, on the machine: the number 10 is above 2, but R is at 72 + 10
    // and the start at 20.
    let o = run(&cycle("G98", "2.", "17."), on("0", "70"));
    assert_eq!(found_travel(&o), NONE);
    let o = run(&cycle("G98", "2.", "19."), on("0", "70"));
    assert_eq!(found_travel(&o), [8]);
    // The other way: the number 12 is above 10, but the start is at 90 and R at 22.
    let o = run(&cycle("G98", "12.", "11."), on("70", "0"));
    assert_eq!(found_travel(&o), [8]);
    let o = run(&cycle("G98", "12.", "9."), on("70", "0"));
    assert_eq!(found_travel(&o), NONE);
    // An incremental cycle counts R from the start level, in the offset of that level.
    let body = "G0 X0 Y0 Z10\nG55 G91\nG99 G81 X1 Z-1 R11 F100\nG80\n";
    assert_eq!(found_travel(&run(body, on("70", "0"))), [6]);
    assert_eq!(found_travel(&run(body, on("60", "0"))), NONE);
}

#[test]
fn a_return_level_that_is_not_known_is_not_a_start_for_more_z() {
    let placed = |g54: &str, g55: &str| {
        let (a, b) = (format!("G54={g54}"), format!("G55={g55}"));
        // A tool length needs an offset with a Z.
        let with_z = (a.clone() + &b).matches(',').count() > 2;
        let lengths: &[&str] = if with_z { &["T1=0"] } else { &[] };
        travel("0,0,0,100,100,100", &[&a, &b], lengths)
    };
    // G98 returns to the higher of Z10 in G54 and R2 in G55.
    let body = |after: &str| {
        format!("G0 X0. Y0. Z10.\nG55 G98 G81 X1. Z1. R2. F100\n{after}\nG80\nG90 G0 Z5.\n")
    };
    // R is at 95 on the machine, so 10 more is past the limit wherever Z10 in G54 is.
    let up = body("G80\nG91 G0 Z10.");
    let on = || placed("0,0", "0,0,93");
    let size = || travel("100,100,100", &[], &[]);
    for t in [on(), placed("0,0,80", "0,0"), placed("0,0", "0,0"), size()] {
        // FANUC returns to the start level, also when R is higher.
        if t == size() {
            assert_eq!(found(&run_on("fanuc", &up, t.clone())), []);
        }
        assert_eq!(found(&run(&up, t)), [("travel-work-offset", 7)]);
    }
    // Each other way to move Z on from there: a G91 cycle, a second G98, an arc in the ZX plane.
    for (after, line) in [
        ("G91 X1. Z-1. R1.", 6),
        ("G80\nG91 G81 X1. Z-1. R1. F100", 7),
        ("G81 X2. Z1. R3.\nG80\nG91 G0 Z10.", 8),
        ("G80\nG98 G81 X2. Z1. R3. F100\nG80\nG91 G0 Z10.", 9),
        ("G80\nG18 G91 G2 X2. I1. K0. F100\nG17", 7),
    ] {
        let o = run(&body(after), on());
        assert_eq!(found(&o), [("travel-work-offset", line)], "{after}");
    }
    // An arc cannot take its end from the offset in force either.
    let o = run(&body("G80\nG3 X2. Z1. R5. F100"), on());
    assert!(said(&o, "arc").contains("Z of another work offset"));
    // No Z from there, an absolute Z, or a G99: nothing is in doubt.
    for after in [
        "X2.\nX3.",
        "G80\nG0 X2.",
        "G80\nG0 Z6.\nG91 G0 Z1.",
        "G99 X2.\nG80\nG91 G0 Z1.",
    ] {
        assert_eq!(found(&run(&body(after), on())), [], "{after}");
    }
    // One offset for both levels: they are compared by their numbers.
    let same = "G0 X0 Y0 Z10\nG98 G81 X1 Z1 R2 F100\nG80\nG91 G0 Z10\n";
    assert_eq!(found(&run(same, placed("0,0", "0,0,93"))), []);
}

#[test]
fn g53_needs_the_unit_only_for_a_position_that_is_checked() {
    let units = |g53: &str, on| {
        let mut cfg = config("linuxcnc");
        cfg.travel = on;
        let text = format!("{g53}\n{HEAD}G0 X1 Y1 Z5\nM30\n");
        let o = gcode_sim::run(&text, "t.nc", None, &cfg).unwrap();
        let of_unit = o.report.issues.iter().filter(|i| i.rule == "units-unset");
        of_unit.map(|i| i.line).collect::<Vec<_>>()
    };
    let limits = || travel(LIMITS, &[], &[]);
    // Without a travel nothing reads the number, and zero is the same in mm and inch.
    assert_eq!(units("G53 G0 Z0", None), NONE);
    assert_eq!(units("G53 G0 Z-1", None), NONE);
    assert_eq!(units("G53 G0 Z0", limits()), NONE);
    assert_eq!(units("G53 G0 Z-1", travel("700,400,500", &[], &[])), NONE);
    // With limits, -1 is a position in a unit that is not known.
    assert_eq!(units("G53 G0 Z-1", limits()), [1]);
}

const NONE: [usize; 0] = [];

/// The lines past a limit; no other travel finding is expected.
fn found_travel(o: &Outcome) -> Vec<usize> {
    let all = o.report.issues.iter();
    let of_travel = all.filter(|i| i.rule.starts_with("travel") && i.severity != Severity::Note);
    of_travel
        .map(|i| {
            assert_eq!(i.rule, "travel");
            i.line
        })
        .collect()
}

#[test]
fn an_arc_of_too_many_turns_is_refused_not_made_coarse() {
    // The circle goes to Y-100, past the limit of -99.9.
    let body = |p: &str| format!("G0 X100 Y0 Z5\nG3 I-100 J0 P{p} F100\n");
    let on = || travel("-100,-99.9,0,100,100,100", &["G54=0,0"], &[]);
    assert_eq!(found(&run(&body("2"), on())), [("travel", 5)]);
    let o = run(&body("2000"), on());
    assert!(!o.report.pass);
    assert!(said(&o, "arc").contains("more than 100000 chords"));
    // Without a travel too: the cut would be as coarse.
    assert!(!run(&body("2000"), None).report.pass);
}

#[test]
fn a_position_is_reported_again_after_a_move_to_a_machine_position() {
    let on = || travel("0,0,0,100,100,100", &["G54=0,0"], &[]);
    // The same line without a move between is one finding.
    let body = "G0 X110 Y0 Z5\nG0 X110\n";
    assert_eq!(found(&run(body, on())), [("travel", 4)]);
    for between in ["G53 G0 X50", "G28", "G28 X50"] {
        let body = format!("G0 X110 Y0 Z5\n{between}\nG0 X110\n");
        let want = [("travel", 4), ("travel", 6)];
        assert_eq!(found(&run(&body, on())), want, "{between}");
    }
    let body = "G0 X0 Y0 Z110\nT1 M6\nG0 Z110\n";
    let on = travel("0,0,0,100,100,100", &["G54=0,0,0"], &["T1=0"]);
    assert_eq!(found(&run(body, on)), [("travel", 4), ("travel", 6)]);
}

#[test]
fn a_step_within_the_noise_still_crosses_a_limit() {
    let on = || travel("0,0,0,100,100,100", &["G54=0,0"], &[]);
    // X100.0000015 is past the limit of 100 by more than the noise, from anywhere; staying there
    // is one finding.
    let body = |from: &str| format!("G0 X{from} Y0 Z5\nG0 X100.0000015\nG0 X100.0000015\n");
    assert_eq!(found(&run(&body("100"), on())), [("travel", 5)]);
    assert_eq!(found(&run(&body("100.0000008"), on())), [("travel", 5)]);
}
