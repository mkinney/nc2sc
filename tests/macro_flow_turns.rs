//! Loops and jumps (#202) in a program that turns a bar in an A axis (#13), on FANUC and Haas: the
//! same turns and cuts as the written-out program, a turn that is jumped over is not made, and a loop
//! with no end stops, however much each turn costs.
//! Provenance: our own hand-written programs; the amounts are worked out by hand beside them.

mod common;

use common::bar::{START, TOOLS, found, setup, text};
use common::config;
use gcode_sim::dialect::Dialect;
use gcode_sim::interp::{Options, Program, interpret_up_to};
use gcode_sim::issue::Severity;
use gcode_sim::rotary::{Bar, Indexed, run_indexed};
use gcode_sim::tools;

const TWO: [&str; 2] = ["fanuc", "haas"];

/// Lines before the body.
const HEAD: usize = 6;

/// A slot 2 mm deep along the top of the bar, whose radius is 14.
const SLOT: &str = "G0 X5. Y0.\nG0 Z12.\nG1 X-20. F300.\nG0 Z30.\n";

/// `after` is what follows the end of the main program.
fn run(control: &str, body: &str, after: &str, cell: f64) -> Indexed {
    let mut cfg = config(control);
    cfg.tools = tools::parse_table(TOOLS).unwrap();
    cfg.resolution = cell;
    let program = format!("O1\n{START}{body}M30\n{after}");
    run_indexed(
        &program,
        "bar.nc",
        None,
        &cfg,
        &[],
        &setup(Bar::Round(28.0)),
    )
    .unwrap()
}

fn go(control: &str, body: &str) -> Indexed {
    run(control, body, "", 0.25)
}

/// The turns and the moves in their order, without line numbers.
fn path(p: &Program) -> Vec<String> {
    let turns = p.turns.iter();
    let turns = turns.map(|t| {
        let mut t = t.clone();
        t.line = 0;
        format!("{t:?}")
    });
    let moves = p.moves.iter();
    let moves = moves.map(|m| format!("{:?} {:?} {:?}", m.kind, m.from, m.to));
    turns.chain(moves).collect()
}

/// Neither has a finding, and both make the same turns and cut the same metal.
fn same(control: &str, with: &str, written: &str) {
    let (a, b) = (go(control, with), go(control, written));
    assert_eq!(found(&a), [], "{control}\n{with}");
    assert_eq!(found(&b), [], "{control}\n{written}");
    assert_eq!(path(&a.program), path(&b.program), "{control}\n{with}");
    let removed = [&a, &b].map(|o| o.report.run.removed_mm3);
    assert_eq!(removed[0], removed[1], "{control}\n{with}");
    assert!(removed[0] > 0.0);
}

fn slots(angles: &[f64]) -> String {
    let one = |a: &f64| format!("G0 A{a:?}\n{SLOT}");
    angles.iter().map(one).collect()
}

#[test]
fn a_loop_of_turns_is_the_written_out_program() {
    let six = slots(&[0.0, 60.0, 120.0, 180.0, 240.0, 300.0]);
    for control in TWO {
        // The angle from a formula. It is in whole degrees, also with no decimal point in the program.
        let whole = format!("#1=0\nWHILE [#1 LT 6] DO1\nG0 A[#1*60]\n{SLOT}#1=[#1+1]\nEND1\n");
        same(control, &whole, &six);
        let jump = format!("#1=0.\nN10 G0 A#1\n{SLOT}#1=[#1+60.]\nIF [#1 LT 360.] GOTO 10\n");
        same(control, &jump, &six);
        // Steps in G91, and the turn is the last thing of the loop: it ends at A360, which is A0.
        let step = format!("#1=0\nWHILE [#1 LT 6] DO1\n{SLOT}G91 G0 A60.\nG90\n#1=[#1+1]\nEND1\n");
        let o = go(control, &step);
        assert_eq!(found(&o), [], "{control}");
        let to: Vec<_> = o.program.turns.iter().skip(1).map(|t| t.to).collect();
        assert_eq!(to, [60.0, 120.0, 180.0, 240.0, 300.0, 360.0].map(Some));
        // Two rounds, each 1 mm deeper: the bar comes back to each angle.
        let deeper = "#2=13.\nWHILE [#2 GE 12.] DO1\n#1=0\nWHILE [#1 LT 2] DO2\nG0 A[#1*90.]\n\
                      G0 X5. Y0.\nG0 Z#2\nG1 X-20. F300.\nG0 Z30.\n#1=[#1+1]\nEND2\n#2=[#2-1.]\nEND1\n";
        let both = slots(&[0.0, 90.0]);
        let written = both.replace("Z12.", "Z13.") + &both;
        same(control, deeper, &written);
    }
}

#[test]
fn a_loop_in_a_macro_turns_the_bar() {
    let main = "G65 P9100 A0. B90. C2.\nG0 Z30.\n";
    // A is #1, B is #2 and C is #3.
    let own =
        format!("O9100\nWHILE [#3 GT 0] DO1\nG0 A#1\n{SLOT}#1=[#1+#2]\n#3=[#3-1.]\nEND1\nM99\n");
    let written = slots(&[0.0, 90.0]) + "G0 Z30.\n";
    for control in TWO {
        let a = run(control, main, &own, 0.25);
        let b = go(control, &written);
        let errors = a.report.issues.iter();
        let errors: Vec<_> = errors.filter(|i| i.severity == Severity::Error).collect();
        assert!(errors.is_empty(), "{control}: {errors:?}");
        assert_eq!(path(&a.program), path(&b.program), "{control}");
        assert_eq!(a.report.run.removed_mm3, b.report.run.removed_mm3);
    }
}

#[test]
fn a_turn_that_is_jumped_over_is_not_made() {
    let rapid = "G0 X-20. Y0.\nG0 Z12.\nG0 Z30.\n";
    let angle = |control: &str, body: &str| {
        let o = go(control, &format!("{body}{rapid}"));
        assert_eq!(found(&o).len(), 1, "{control} {body}: {:?}", found(&o));
        let said = text(&o, "rapid-into-stock");
        said[said.rfind('(').unwrap()..].to_string()
    };
    for control in TWO {
        for (body, want) in [
            ("GOTO 10\nG0 A90.\nN10\n", "(A0)"),
            ("G0 A45.\nGOTO 10\nG0 A90.\nN10\n", "(A45)"),
            ("#1=1\nIF [#1 EQ 1] GOTO 10\nG0 A90.\nN10\n", "(A0)"),
            ("#1=2\nIF [#1 EQ 1] GOTO 10\nG0 A90.\nN10\n", "(A90)"),
            ("#1=0\nWHILE [#1 GT 0] DO1\nG0 A90.\nEND1\n", "(A0)"),
            (
                "GOTO 20\nN10 G0 A30.\nGOTO 30\nN20 G0 A90.\nGOTO 10\nN30\n",
                "(A30)",
            ),
            // Only the angle is set or not, and the turn is made in each case.
            ("#1=1\n#2=90.\nIF [#1 EQ 1] THEN #2=30.\nG0 A#2\n", "(A30)"),
            ("#1=2\n#2=90.\nIF [#1 EQ 1] THEN #2=30.\nG0 A#2\n", "(A90)"),
            // In G91 only the turns that are made add up.
            ("G91\nG0 A10.\nGOTO 10\nG0 A20.\nN10 G0 A5.\nG90\n", "(A15)"),
        ] {
            assert_eq!(angle(control, body), want, "{control}\n{body}");
        }
    }
}

#[test]
fn a_turn_in_a_line_with_a_slash() {
    for control in TWO {
        // As with the switch off, which the warning says; also in each run of a loop.
        let body = "#1=0\nWHILE [#1 LT 2] DO1\n/G91 G0 A45.\n#1=[#1+1]\nEND1\nG90\n";
        let o = go(control, &format!("{body}{SLOT}"));
        assert_eq!(found(&o), [("block-skip", HEAD + 3)], "{control}");
        assert_eq!(o.program.turns.last().unwrap().to, Some(90.0));
        // An angle that depends on the switch is no angle, and no loop is run by it.
        let o = go(control, &format!("#1=0.\n/#1=90.\nG0 A#1\n{SLOT}"));
        assert!(found(&o).contains(&("macro", HEAD + 3)), "{control}");
        assert!(!o.report.pass);
        let o = go(
            control,
            "#1=0\n/#1=90\nWHILE [#1 LT 90] DO1\nG0 A90.\nEND1\n",
        );
        assert!(found(&o).contains(&("macro", HEAD + 3)), "{control}");
        // A jump with a slash decides by the switch if the bar turns.
        let o = go(control, &format!("/GOTO 10\nG0 A90.\nN10\n{SLOT}"));
        assert!(found(&o).contains(&("macro", HEAD + 1)), "{control}");
        assert!(!o.report.pass);
    }
}

#[test]
fn a_turn_is_looked_at_in_each_run_of_a_loop() {
    // The tool goes 4 mm lower in each run: at Z18 and Z14 it is over the bar, and at Z10, over
    // its middle, 4 mm inside the circle of 14.
    let body = "#1=18.\nG0 X-20. Y0.\nWHILE [#1 GE 10.] DO1\nG1 Z#1 F300.\nG0 A[#1*10.]\n\
                #1=[#1-4.]\nEND1\nG0 Z30.\n";
    for control in TWO {
        let o = go(control, body);
        let low: Vec<_> = found(&o)
            .into_iter()
            .filter(|f| f.0 == "a-turns-low")
            .collect();
        assert_eq!(low, [("a-turns-low", HEAD + 5)], "{control}");
        let said = text(&o, "a-turns-low");
        assert!(
            said.contains("from A140 to A100") && said.contains("4.000 mm inside"),
            "{said}"
        );
    }
}

fn errors(o: &Indexed) -> Vec<(&'static str, usize)> {
    let all = o.report.issues.iter();
    let all = all.filter(|i| i.severity == Severity::Error);
    all.map(|i| (i.rule, i.line)).collect()
}

/// Long lines reach the most text of a run (64 MiB) after about a thousand runs, so the tests are
/// quick. A loop of short ones stops after a million: tests/macro_flow.rs.
fn long() -> String {
    format!("({})\n", "-".repeat(60_000))
}

#[test]
fn a_loop_of_turns_with_no_end_stops() {
    let long = long();
    // Nothing moves, so only the lines that are run again can end it.
    for (control, body) in [
        ("haas", format!("G91\nDO1\n{long}G0 A10.\nEND1\n")),
        ("fanuc", format!("G91\nN10 G0 A10.\n{long}GOTO 10\n")),
    ] {
        let o = go(control, &body);
        let found = errors(&o);
        assert!(found.len() == 1 && found[0].0 == "too-large", "{found:?}");
        assert!(!o.report.pass && o.program.unending, "{control}");
        assert!(o.program.moves.is_empty());
        // Each turn counts, past A360 too.
        let last = o.program.turns.last().unwrap().to.unwrap();
        let runs = o.program.turns.len() - 1;
        assert!(runs > 1000 && last == 10.0 * runs as f64, "{runs} {last}");
    }
}

#[test]
fn a_loop_of_turns_and_cuts_with_no_end_stops() {
    let body = format!("DO1\n{}G0 A90.\n{SLOT}G0 A0.\n{SLOT}END1\n", long());
    let o = run("haas", &body, "", 1.0);
    let found = errors(&o);
    assert!(found.len() == 1 && found[0].0 == "too-large", "{found:?}");
    assert!(!o.report.pass && o.program.unending);
    // The bar is there, with the two slots once: each is less than 25 x 6 x 2 mm.
    let removed = o.report.run.removed_mm3;
    assert!((200.0..600.0).contains(&removed), "{removed}");
}

#[test]
fn only_a_program_that_is_ended_in_a_loop_has_no_end() {
    let read = |body: &str, most: usize| {
        let text = format!("O1\nG21 G90 G17\nT1 M6\nS5000 M3\nG0 X0. Y0. Z5.\n{body}M30\n");
        let d = Dialect::by_name("haas").unwrap();
        interpret_up_to(&text, &d, &Options::default(), most)
    };
    let ten = "#1=0\nWHILE [#1 LT 10] DO1\nG0 X#1\n#1=[#1+1]\nEND1\n";
    for (body, most, unending) in [
        (ten, 500, false),
        // The most moves, in the loop and in a program with none.
        (ten, 5, true),
        ("G0 X1.\nG0 X2.\nG0 X3.\n", 2, false),
        ("DO1\nEND1\n", 500, true),
        ("DO1\n\n\n\n\n\n\n\n\n\n\n\nEND1\n", 100, true),
        // A jump down is no loop.
        ("GOTO 10\nN10 G0 X1.\nG0 X2.\nG0 X3.\n", 2, false),
    ] {
        let p = read(body, most);
        assert_eq!(p.unending, unending, "{body}");
        let ended = p.issues.iter().any(|i| i.severity == Severity::Error);
        assert_eq!(ended, unending || most == 2, "{body}: {:?}", p.issues);
    }
}
