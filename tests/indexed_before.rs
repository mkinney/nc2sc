//! Several programs in order on one bar (#208): each one cuts what the ones before it left, and the
//! findings and lines of each keep its name. The programs are written by hand here.

mod common;

use common::bar::{START, TOOLS, found, setup, text};
use gcode_sim::rotary::{Bar, Indexed, MAX_BEFORE, run_indexed_after};
use gcode_sim::tools;

/// The line of the first block of a body.
const FIRST: usize = 6;

/// A slot 5 mm deep and 6 mm wide at Y0 from X-30 to beyond the free end, on a bar of 20 mm (its top is
/// at Z10), in feed moves that come in from the free end.
const SLOT: &str = "G0 X10. Y0.\nG0 Z5.\nG1 X-30. F300.\nG0 Z30.\n";
/// The tool goes down at rapid in that slot, to 0.5 mm over its floor.
const INTO: &str = "G0 X-20. Y0.\nG0 Z5.5\nG0 Z30.\n";

fn program(body: &str) -> String {
    format!("{START}{body}M30\n")
}

fn try_run(before: &[(&str, &str)], last: &str) -> Result<Indexed, String> {
    let mut cfg = common::config("haas");
    cfg.tools = tools::parse_table(TOOLS).unwrap();
    let before: Vec<(String, String)> = (before.iter())
        .map(|(name, text)| (name.to_string(), text.to_string()))
        .collect();
    let given = setup(Bar::Square(20.0));
    run_indexed_after(&before, (last, "last.nc"), None, &cfg, &[], &given)
}

fn run(before: &[(&str, &str)], last: &str) -> Indexed {
    try_run(before, last).unwrap()
}

#[test]
fn a_program_goes_on_in_the_slot_that_another_one_left() {
    let alone = run(&[], &program(INTO));
    assert_eq!(found(&alone), [("rapid-into-stock", FIRST + 1)]);
    let after = run(&[("first.nc", &program(SLOT))], &program(INTO));
    assert_eq!(found(&after), [], "{:?}", after.report.issues);
    assert!(after.report.pass);
    let bar = after.report.bar.as_ref().unwrap();
    assert_eq!(bar.before.len(), 1);
    assert_eq!(bar.before[0].program, "first.nc");
    assert!(bar.before[0].run.removed_mm3 > 800.0);
    assert_eq!(after.report.run.removed_mm3, 0.0);
    assert_eq!((bar.before[0].turns, bar.turns), (1, 2));
}

#[test]
fn a_slot_at_another_angle_is_there_too() {
    let side = format!("G0 A90.\n{SLOT}G0 A0.\n");
    let into = format!("G0 A90.\n{INTO}G0 A0.\n");
    let o = run(&[("first.nc", &program(&side))], &program(&into));
    assert_eq!(found(&o), [], "{:?}", o.report.issues);
    // At A0 that slot is a side, so the top is whole.
    let o = run(&[("first.nc", &program(&side))], &program(INTO));
    assert_eq!(found(&o), [("rapid-into-stock", FIRST + 1)]);
    // The two programs give the part that one program with both gives.
    let one = run(&[], &program(&format!("{side}{SLOT}")));
    let two = run(&[("first.nc", &program(&side))], &program(SLOT));
    let volume = |o: &Indexed| {
        let bar = o.report.bar.as_ref().unwrap();
        let before = bar.before.iter().map(|b| b.run.removed_mm3);
        o.report.run.removed_mm3 + before.sum::<f64>()
    };
    assert!((volume(&one) - volume(&two)).abs() < 1e-6);
    assert_eq!(one.part().t.len(), two.part().t.len());
}

#[test]
fn an_error_of_an_earlier_program_fails_the_run_and_has_its_name() {
    let o = run(&[("first.nc", &program(INTO))], &program("G0 Z40.\n"));
    assert!(!o.report.pass && o.report.errors == 1);
    let said = text(&o, "rapid-into-stock");
    assert!(said.ends_with("(A0) (in first.nc)"), "{said}");
    let bar = o.report.bar.as_ref().unwrap();
    assert_eq!(
        (bar.before[0].errors, o.report.run.rapid_into_stock),
        (1, 0)
    );
    // A turn with the tool low, in the first of three.
    let low = program("G0 X-20. Y0.\nG0 Z12.\nG0 A90.\nG0 Z30.\nG0 A0.\n");
    let quiet = program("G0 Z40.\n");
    let o = run(&[("a.nc", &low), ("b.nc", &quiet)], &quiet);
    assert!(text(&o, "a-turns-low").ends_with("(in a.nc)"));
    let bar = o.report.bar.as_ref().unwrap();
    assert_eq!(bar.least_turn_room_program.as_deref(), Some("a.nc"));
    assert_eq!(bar.least_turn_room_line, Some(FIRST + 2));
}

#[test]
fn a_program_after_one_that_did_not_end_at_a0_must_say_its_angle() {
    let turned = program("G0 A90.\n");
    // As START, but with no A word; the cut is at A0 here and at A90 on the machine.
    let bare = program(SLOT).replace("G0 A0.\n", "");
    let o = run(&[("first.nc", &turned)], &bare);
    assert!(!o.report.pass);
    assert!(text(&o, "a-not-set").contains("did not leave the bar at A0"));
    // After a program that ends at A0 it is the warning of a single program.
    let o = run(&[("first.nc", &program("G0 Z40.\n"))], &bare);
    assert!(o.report.pass);
    assert!(text(&o, "a-not-set").contains("A0 is assumed"));
    // A program with no A word in between changes nothing.
    let still = "G21 G90 G17 G54\nT1 M6\nG0 Z40.\nM30\n";
    let o = run(&[("a.nc", &turned), ("b.nc", still)], &bare);
    assert!(!o.report.pass);
}

#[test]
fn two_programs_with_two_work_offsets_are_an_error() {
    let other = program("G0 Z40.\n").replace("G54", "G55");
    let o = run(&[("first.nc", &other)], &program("G0 Z40.\n"));
    assert!(text(&o, "a-work-offsets").contains("G54, G55"));
    assert!(!o.report.pass);
}

#[test]
fn the_line_of_an_earlier_program_is_named_in_the_comparison() {
    let model = common::block([-50.0, -10.0, -10.0], [0.0, 10.0, 10.0]);
    let mut cfg = common::config("haas");
    cfg.tools = tools::parse_table(TOOLS).unwrap();
    // The first program cuts 5 mm deep, the last one 1 mm deep somewhere else.
    let shallow = program("G0 X-40. Y-20.\nG0 Z9.\nG1 Y20. F300.\nG0 Z30.\n");
    let before = [("first.nc".to_string(), program(SLOT))];
    let given = setup(Bar::Square(20.0));
    let last = (&*shallow, "last.nc");
    let o = run_indexed_after(&before, last, Some(&model), &cfg, &[], &given).unwrap();
    let d = o.report.deviation.as_ref().unwrap();
    assert!((d.max_overcut.amount_mm - 5.0).abs() < 1e-6, "{d:?}");
    assert_eq!(d.max_overcut.line as usize, FIRST + 2);
    assert_eq!(d.max_overcut.program.as_deref(), Some("first.nc"));
    let lines: Vec<(usize, Option<&str>)> = (d.overcut_by_line.iter())
        .map(|b| (b.line as usize, b.program.as_deref()))
        .collect();
    assert_eq!(lines, [(FIRST + 2, Some("first.nc")), (FIRST + 2, None)]);
}

#[test]
fn programs_that_cannot_be_told_apart_or_are_too_many_are_refused() {
    let p = program("G0 Z40.\n");
    let said = |before: &[(&str, &str)]| try_run(before, &p).err().unwrap_or_default();
    assert!(said(&[("last.nc", &p)]).contains("the name last.nc"));
    assert!(said(&[("a.nc", &p), ("a.nc", &p)]).contains("the name a.nc"));
    let names: Vec<String> = (0..=MAX_BEFORE).map(|k| format!("{k}.nc")).collect();
    let many: Vec<(&str, &str)> = names.iter().map(|n| (&**n, &*p)).collect();
    assert!(said(&many).contains("at most 15"));
    assert_eq!(said(&many[1..]), "");
}
