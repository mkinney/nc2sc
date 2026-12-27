//! No turn of A passes in silence when the height of the tool is not known or too low (#207). The
//! programs are written by hand here, and the heights are worked out by hand beside them.

mod common;

use common::bar::{found, setup, text};
use common::config;
use gcode_sim::rotary::{Bar, Indexed, Round, Setup, Side, run_indexed};
use gcode_sim::tools;
use gcode_sim::travel::Travel;

/// The controls that read a bar.
const ALL: [&str; 8] = [
    "haas", "linuxcnc", "tormach", "fanuc", "centroid", "grblhal", "mach3", "mach4",
];
const LOW: &str = "a-turns-low";
const OPEN: &str = "a-turn-not-judged";

type Turns = Vec<(&'static str, usize)>;

/// The machine of the issue: with a length of L for T1, machine Z0 is Z(290 - L) of the work.
fn machine(length: &[&str], offset: &str) -> Option<Travel> {
    let length: Vec<String> = length.iter().map(|l| l.to_string()).collect();
    let travel = Some("-300,-200,-300,0,0,0");
    Travel::parse(travel, &[offset.into()], &length).unwrap()
}

/// A square bar of 20 mm from X0 to X40: its corners sweep a radius of 14.142, and no chuck.
fn bar() -> Setup {
    Setup {
        a90_top: Some(Side::Back),
        ..Setup::new(Bar::Square(20.0), [0.0, 40.0])
    }
}

const TABLE: &str = "units mm
1 flat 30 flute=30 stickout=50 holder=40x30
2 flat 6 flute=30 stickout=50 holder=40x30
";

fn run(control: &str, program: &str, travel: Option<Travel>, given: &Setup) -> Indexed {
    let mut cfg = config(control);
    cfg.tools = tools::parse_table(TABLE).unwrap();
    cfg.travel = travel;
    run_indexed(program, "a.nc", None, &cfg, &[], given).unwrap()
}

const G54: &str = "G54=-150,-100,-290";
const HEAD: &str = "G21 G17 G90 G94 G40 G49 G80\nG54\nT1 M6\nG43 H1\n";

/// The findings that this file is about, by rule and line.
fn turns(o: &Indexed) -> Turns {
    let mut all = found(o);
    all.retain(|f| [LOW, OPEN].contains(&f.0));
    all
}

/// What `body` gives on `control`, from line 5 on, without the numbers of the machine.
fn plain(control: &str, body: &str) -> Turns {
    turns(&run(control, &format!("{HEAD}{body}M30\n"), None, &bar()))
}

/// The same with them.
fn placed(control: &str, body: &str, length: &str) -> Indexed {
    let program = format!("{HEAD}{body}M30\n");
    run(control, &program, machine(&[length], G54), &bar())
}

/// The program of the issue.
const ISSUE: &str = "G21 G17 G90 G91.1 G94 G40 G49 G80
G54
G53 G0 Z0
T1 M6
G43 H1
S5000 M3
G53 G0 Z0
G0 A0
G0 X5 Y0
G53 G0 Z0
G0 A90
G53 G0 Z0
M5
M30
";

#[test]
fn the_program_of_the_issue_fails_with_the_numbers_and_warns_without() {
    let given = Setup {
        chuck: Some(Round {
            diameter_mm: 40.0,
            face_x_mm: 40.0,
        }),
        ..bar()
    };
    // Machine Z0 is Z10 of the work: 290 - 280.
    let o = run("tormach", ISSUE, machine(&["T1=280"], G54), &given);
    assert!(turns(&o).contains(&(LOW, 11)), "{:?}", o.report.issues);
    assert!(!o.report.pass);
    let mut all = o.report.issues.iter();
    let said = all.find(|i| i.line == 11 && i.rule == LOW).unwrap();
    // The chuck is 35 mm from the middle of the tool, past its holder.
    let want = "4.142 mm inside the circle that the bar";
    assert!(
        said.text.contains("Z10.000") && said.text.contains(want),
        "{}",
        said.text
    );
    let o = run("tormach", ISSUE, None, &given);
    assert_eq!(turns(&o), [(OPEN, 8), (OPEN, 11)]);
    let own = o.report.bar.as_ref().unwrap();
    assert_eq!((own.turns, own.turns_not_judged), (2, 2));
    assert_eq!(own.least_turn_room_mm, None);
    let said = text(&o, OPEN);
    for want in ["--travel", "--work-offset G54=X,Y,Z", "--tool-length T1="] {
        assert!(said.contains(want), "{want}: {said}");
    }
}

#[test]
fn a_turn_at_a_machine_position_is_judged_with_the_numbers_on_each_control() {
    let up = "G0 X5. Y0. Z100.\nG53 G0 Z0.\nG0 A90.\n";
    for control in ALL {
        for length in ["T1=280", "T1=275.859"] {
            let o = placed(control, up, length);
            assert_eq!(turns(&o), [(LOW, 7)], "{control} {length}");
        }
        // Z14.143 is just high enough.
        let o = placed(control, up, "T1=275.857");
        assert_eq!(turns(&o), [], "{control}");
        let own = o.report.bar.as_ref().unwrap();
        assert_eq!((own.turns, own.turns_not_judged), (1, 0));
        let room = own.least_turn_room_mm.unwrap();
        assert!((0.0..0.01).contains(&room), "{control} {room}");
        // Without them, and with a part of them.
        assert_eq!(plain(control, up), [(OPEN, 7)], "{control}");
        let program = format!("{HEAD}{up}M30\n");
        let some = run(control, &program, machine(&[], "G54=-150,-100"), &bar());
        assert_eq!(turns(&some), [(OPEN, 7)], "{control}");
        let said = text(&some, OPEN);
        assert!(!said.contains("--travel"), "{said}");
    }
}

#[test]
fn a_machine_position_other_than_zero_in_mm_and_in_inches() {
    let inch = HEAD.replace("G21", "G20");
    for control in ALL {
        // The tip is at 290 - 260 = 30 mm at machine zero. 30 - 15.9 = 14.1 and 30 - 15.8 = 14.2;
        // 0.63 in is 16.002 mm and 0.62 in is 15.748 mm.
        for (head, z, want) in [
            (HEAD, "-15.9", vec![(LOW, 7)]),
            (HEAD, "-15.8", vec![]),
            (inch.as_str(), "-0.63", vec![(LOW, 7)]),
            (inch.as_str(), "-0.62", vec![]),
        ] {
            let program = format!("{head}G0 X0.2 Y0. Z3.\nG53 G0 Z{z}\nG0 A90.\nM30\n");
            let program = program.replace("Z3.\n", if head == HEAD { "Z100.\n" } else { "Z3.\n" });
            let o = run(control, &program, machine(&["T1=260"], G54), &bar());
            assert_eq!(turns(&o), want, "{control} {z}");
        }
    }
}

#[test]
fn g28_and_g30_are_known_only_where_a_manual_says_it() {
    for control in ALL {
        for home in ["G91 G28 Z0.\nG90\n", "G91 G30 Z0.\nG90\n", "G28\nG90\n"] {
            let body = format!("G0 X5. Y0. Z100.\n{home}G0 A90.\n");
            let own = plain(control, &body);
            assert_eq!(own.last(), Some(&(OPEN, 8)), "{control} {home}");
            // Haas: G28 ends at machine zero (96-8210 p.371), Z10 here.
            let known = control == "haas" && home.contains("G28");
            let want = if known { LOW } else { OPEN };
            // A bare G28 moves X too: machine X0 is X150 of the work, past the bar.
            let got = turns(&placed(control, &body, "T1=280"));
            if !(known && home.starts_with("G28")) {
                assert_eq!(got.last(), Some(&(want, 8)), "{control} {home}");
            }
        }
        let body = "G0 X5. Y0. Z100.\nG91 G28 Z0.\nG90\nG0 A90.\n";
        let high = turns(&placed(control, body, "T1=270"));
        assert_eq!(high.is_empty(), control == "haas", "{control} {high:?}");
    }
}

#[test]
fn a_g28_that_turns_a_is_judged_at_the_point_that_it_goes_through() {
    for control in ALL {
        // It goes down to Z5 and turns A there.
        let down = "G0 X5. Y0. Z100.\nG28 Z5. A0.\n";
        assert_eq!(plain(control, down), [(LOW, 6)], "{control}");
        // A alone, with the tool up.
        let alone = "G0 X5. Y0. Z100.\nG28 A0.\n";
        assert_eq!(plain(control, alone), [], "{control}");
        // Up to a place that is not known, and a G53 of A with Z.
        let up = "G0 X5. Y0. Z100.\nG91 G28 Z0. A0.\n";
        assert_eq!(plain(control, up), [(OPEN, 6)], "{control}");
        let own = "G0 X5. Y0. Z100.\nG53 G0 Z0. A0.\n";
        assert_eq!(plain(control, own), [(OPEN, 6)], "{control}");
        let got = turns(&placed(control, own, "T1=280"));
        assert_eq!(got, [(LOW, 6)], "{control}");
    }
}

#[test]
fn a_turn_after_a_tool_change_or_before_the_first_z() {
    for control in ALL {
        let start = "G21 G17 G90 G54\nG0 A0.\nM30\n";
        let o = run(control, start, None, &bar());
        assert_eq!(turns(&o), [(OPEN, 2)], "{control}");
        assert_eq!(plain(control, "G0 A90.\n"), [(OPEN, 5)], "{control}");
        // Its own block goes up: from where, is not known.
        let up = plain(control, "G0 A90. Z100.\n");
        assert_eq!(up, [(OPEN, 5)], "{control}");
        assert_eq!(plain(control, "G0 A90. Z12.\n"), [(LOW, 5)], "{control}");
        assert_eq!(plain(control, "G0 Z100.\nG0 A90.\n"), [], "{control}");
        // In the block of the change.
        let own = plain(control, "G0 Z100.\nT2 M6 G0 A90.\n");
        assert_eq!(own, [(OPEN, 6)], "{control}");
        let own = "G0 X5. Y0. Z100.\nT2 M6 G0 A90.\n";
        let got = turns(&placed(control, own, "T2=200"));
        assert_eq!(got, [(OPEN, 6)], "{control}");
    }
    // Haas leaves Z at machine zero (96-8210 p.245), Z10 with T1 of 280 mm.
    let body = "G0 X5. Y0.\nG0 A90.\n";
    assert_eq!(turns(&placed("haas", body, "T1=280")), [(LOW, 6)]);
    assert_eq!(turns(&placed("haas", body, "T1=270")), []);
}

/// A program that takes no length offset before `body`.
fn bare(control: &str, body: &str, length: &[&str]) -> Turns {
    let program = format!("G21 G17 G90 G54\nT1 M6\n{body}M30\n");
    let travel = (!length.is_empty()).then(|| machine(length, G54)).flatten();
    turns(&run(control, &program, travel, &bar()))
}

#[test]
fn a_z_that_was_written_without_the_length_of_the_tool() {
    for control in ALL {
        // One tool that was set by hand, in the whole program: its Z is the tip.
        let by_hand = "G0 X5. Y0. Z30.\nG0 A90.\n";
        assert_eq!(bare(control, by_hand, &[]), [], "{control}");
        // The offset comes after the Z: the tip is lower by the length.
        let late = "G0 X5. Y0. Z30.\nG0 A90.\nG43 H1 Z40.\nG0 A180.\n";
        assert_eq!(bare(control, late, &[]), [(OPEN, 4)], "{control}");
        assert_eq!(bare(control, late, &["T1=100"]), [(LOW, 4)], "{control}");
        assert_eq!(bare(control, late, &["T1=10"]), [], "{control}");
        // A second tool with no offset.
        let second = "G0 X5. Y0. Z30.\nG0 A90.\nT2 M6\nG0 Z30.\nG0 A180.\n";
        assert_eq!(bare(control, second, &[]), [(OPEN, 7)], "{control}");
        // The offset of T1 is still in force, or is taken again, with T2.
        for h in ["", "G43 H1 "] {
            let old = format!("G0 G43 H1 Z30.\nG0 A90.\nT2 M6\n{h}G0 Z30.\nG0 A180.\n");
            assert_eq!(bare(control, &old, &[]), [(OPEN, 7)], "{control} {h}");
        }
        // A number that no tool of the program has is the user's: it is a note already.
        let far = "G0 G43 H21 Z30.\nG0 A90.\n";
        assert_eq!(bare(control, far, &[]), [], "{control}");
        let right = "G0 G43 H1 Z30.\nG0 A90.\nT2 M6\nG43 H2 Z30.\nG0 A180.\n";
        assert_eq!(bare(control, right, &[]), [], "{control}");
    }
}

#[test]
fn a_length_offset_that_ends_before_the_turn() {
    for control in ALL {
        // A new Z is one of the spindle.
        let low = "G0 X5. Y0. Z30.\nG49\nG0 Z30.\nG0 A90.\n";
        assert_eq!(plain(control, low), [(OPEN, 8)], "{control}");
        let got = turns(&placed(control, low, "T1=100"));
        assert_eq!(got, [(LOW, 8)], "{control}");
        // With no new Z the tool stays (LinuxCNC p.900), or a control can move it.
        let alone = "G0 X5. Y0. Z30.\nG49\nG0 A90.\n";
        let stays = matches!(control, "linuxcnc" | "tormach");
        let want = if stays { vec![] } else { vec![(OPEN, 7)] };
        assert_eq!(plain(control, alone), want, "{control}");
        assert_eq!(turns(&placed(control, alone, "T1=100")), want, "{control}");
        assert_eq!(turns(&placed(control, alone, "T1=10")), [], "{control}");
    }
    // FANUC clears it when Z goes to a machine position (B-64694EN-2/01 p.119).
    let after = "G0 X5. Y0. Z30.\nG53 G0 Z0.\nG0 Z30.\nG0 A90.\n";
    assert_eq!(plain("fanuc", after), [(OPEN, 8)]);
    assert_eq!(plain("haas", after), []);
    let again = after.replace("G0 Z30.\nG0 A", "G43 H1 Z30.\nG0 A");
    assert_eq!(plain("fanuc", &again), []);
    // Mach3: G43 with no H is an offset of zero (p.127).
    let no_h = "G49\nG43\nG0 X5. Y0. Z30.\nG0 A90.\n";
    assert_eq!(plain("mach3", no_h), [(OPEN, 8)]);
    assert_eq!(plain("linuxcnc", no_h), []);
}

#[test]
fn a_z_of_a_work_offset_that_the_program_has_not_named_yet() {
    let program = "G21 G17 G90
T1 M6
G43 H1
G0 X5. Y0. Z30.
G0 A90.
G55
G0 Z30.
G0 A0.
M30
";
    for control in ALL {
        let o = run(control, program, None, &bar());
        assert_eq!(turns(&o), [(OPEN, 5)], "{control}");
        // It never names one: it is the one that you gave the bar in.
        let none = program.replace("G55\n", "G90\n");
        assert_eq!(turns(&run(control, &none, None, &bar())), [], "{control}");
        // Two of them are an error.
        let two = program.replace("G21 G17", "G54 G21 G17");
        let two = found(&run(control, &two, None, &bar()));
        assert!(two.contains(&("a-work-offsets", 0)), "{control}");
    }
}

#[test]
fn a_cycle_that_goes_back_to_an_unknown_height() {
    let whole = |z: &str| {
        let hole = "G98 G81 X5. Y0. Z-2. R16. F100.\nG80\nG0 A90.\n";
        format!("G0 X5. Y0.{z}\n{hole}")
    };
    for control in ["haas", "linuxcnc", "tormach", "fanuc", "centroid"] {
        let own = plain(control, &whole(""));
        assert_eq!(own.last(), Some(&(OPEN, 8)), "{control}");
        assert_eq!(plain(control, &whole(" Z30.")), [], "{control}");
        // Back to R, which is written.
        let r = whole("").replace("G98", "G99");
        assert_eq!(plain(control, &r), [], "{control}");
    }
}

#[test]
fn a_tool_with_no_shape_is_judged_by_its_tip_only() {
    // Beside the bar at Z0 the cutter can be of any width; over all that turns it is clear.
    for (z, y, want) in [("0.", "-40.", vec![(OPEN, 4)]), ("20.", "0.", vec![])] {
        let p = format!("G21 G17 G90 G54\nT9 M6\nG0 X5. Y{y} Z{z}\nG0 A90.\nM30\n");
        assert_eq!(turns(&run("linuxcnc", &p, None, &bar())), want, "{z}");
    }
}

#[test]
fn past_the_end_of_the_bar_a_turn_is_clear_at_any_height() {
    // The nose has a radius of 25, and the bar ends at X0.
    let body = |x: &str| format!("G0 X{x} Y0. Z100.\nG91 G28 Z0.\nG90 G0 A90.\n");
    let given = Setup {
        nose: Some(50.0),
        ..bar()
    };
    for (x, want) in [("-26.", vec![]), ("-24.", vec![(OPEN, 7)])] {
        let program = format!("{HEAD}{}M30\n", body(x));
        let o = run("linuxcnc", &program, None, &given);
        assert_eq!(turns(&o), want, "{x}");
        // Without the nose nothing says how wide the spindle is.
        assert_eq!(plain("linuxcnc", &body(x)), [(OPEN, 7)], "{x}");
    }
}

#[test]
fn a_subprogram_and_a_block_with_a_slash_are_judged_as_they_run() {
    let sub = "G21 G17 G90 G54
T1 M6
G0 G43 H1 Z30.
M98 P100
G53 G0 Z0.
M98 P100
M30
O100
G0 A90.
G0 A0.
M99
";
    let o = run("haas", sub, None, &bar());
    // Both turns of the second call.
    assert_eq!(turns(&o), [(OPEN, 9), (OPEN, 10)]);
    let own = o.report.bar.as_ref().unwrap();
    assert_eq!((own.turns, own.turns_not_judged), (4, 2));
    assert_eq!(plain("haas", "/G0 A90.\n"), [(OPEN, 5)]);
}

#[test]
fn a_program_with_every_turn_judged_has_no_warning_of_it() {
    let program = "G21 G90 G17 G54
T1 M6
S5000 M3
G0 Z30.
G0 A0.
G0 A90.
G0 A180.
M30
";
    let mut cfg = config("haas");
    cfg.tools = tools::parse_table(TABLE).unwrap();
    let given = setup(Bar::Round(28.0));
    let o = run_indexed(program, "a.nc", None, &cfg, &[], &given).unwrap();
    assert_eq!(found(&o), []);
    let own = o.report.bar.as_ref().unwrap();
    assert_eq!((own.turns, own.turns_not_judged), (3, 0));
}
