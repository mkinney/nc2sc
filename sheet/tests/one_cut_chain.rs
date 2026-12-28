//! A piece missed in a notch, in line with the top of its plate, when the same cut goes round other parts
//! too, also larger ones (#190). And the right programs beside them, and what is still missed with no
//! message. Provenance: our own programs; the first one is from the issue.

mod common;

use common::*;
use nc2sc_sheet::pieces::Kind;
use nc2sc_sheet::process::ProcessOptions;
use nc2sc_sheet::{Config, Report};

type Path = Vec<[f64; 2]>;

const NONE: [&str; 0] = [];

fn with(path: &[[f64; 2]], process: ProcessOptions) -> Report {
    let word = |p: &[f64; 2]| format!("X{:.3} Y{:.3}", p[0], p[1]);
    let blocks = path[1..].iter().map(|p| format!("G1 {} F1000.\n", word(p)));
    let cfg = Config {
        offset_path: true,
        sheet: None,
        process,
        ..config()
    };
    let blocks: String = blocks.collect();
    go_with(&[cut(&word(&path[0]), blocks.trim_end())], &cfg).report
}

fn plain(path: &[[f64; 2]]) -> Report {
    with(path, ProcessOptions::default())
}

/// A plate of 60 by 40 mm with a notch of 10 by 30 mm from X25, cut first. The top goes on over the mouth
/// and stops `gap` mm short of the other side. With 0 the piece comes out, with 10 the notch is open.
fn plate(gap: f64) -> Path {
    vec![
        [35.0, 66.0],
        [35.0, 10.0],
        [25.0, 10.0],
        [25.0, 40.0],
        [0.0, 40.0],
        [0.0, 0.0],
        [60.0, 0.0],
        [60.0, 40.0],
        [25.0 + gap, 40.0],
        [25.0 + gap, 46.0],
    ]
}

/// The first part of the issue, a square of `size` mm with its right side at X-10, before `path`.
fn after_square(size: f64, path: Path) -> Path {
    let (right, left, top, low) = (-10.0, -10.0 - size, 60.0, 60.0 - size);
    let lead = right - 0.5 * size;
    let mut out = vec![
        [lead, 66.0],
        [lead, top],
        [right, top],
        [right, low],
        [left, low],
        [left, top],
        [lead, top],
        [lead, 66.0],
    ];
    out.extend(path);
    out
}

fn turned(mut path: Path) -> Path {
    path.reverse();
    path
}

fn mirrored(path: Path) -> Path {
    path.into_iter().map(|[x, y]| [-x, y]).collect()
}

/// The same path both ways round, and its mirror image.
fn ways(path: Path) -> [Path; 3] {
    [path.clone(), turned(path.clone()), mirrored(path)]
}

fn named(r: &Report, place: &str) -> usize {
    let at = |text: &str| text.contains("stays on the sheet, held by") && text.contains(place);
    let found = r.issues.iter().filter(|i| i.rule == "open-cut");
    found.filter(|i| at(&i.text)).count()
}

#[test]
fn a_piece_missed_beside_a_part_of_any_size_is_a_warning() {
    // The program of the issue has 70 mm. With 43 mm the warning was there before, with 47 it was not.
    for size in [10.0, 43.0, 47.0, 70.0, 80.0] {
        for path in [
            after_square(size, plate(2.0)),
            turned(after_square(size, plate(2.0))),
        ] {
            let r = plain(&path);
            assert_eq!(rules(&r), ["open-cut"], "{size}: {:?}", r.issues);
            assert!(r.pass, "{size}");
            for part in [
                "between X25.000 Y10.000 and X35.000 Y40.000 (mm) stays on the sheet",
                "held by the 2.000 mm at X26.000 Y40.000",
            ] {
                assert_eq!(named(&r, part), 1, "{size}: {part}: {:?}", r.issues);
            }
        }
        let r = plain(&mirrored(after_square(size, plate(2.0))));
        assert_eq!(rules(&r), ["open-cut"], "{size}: {:?}", r.issues);
    }
}

#[test]
fn the_gap_does_not_hide_it() {
    for gap in [1.5, 3.0, 4.0] {
        for path in ways(after_square(70.0, plate(gap))) {
            let r = plain(&path);
            assert_eq!(rules(&r), ["open-cut"], "{gap}: {:?}", r.issues);
        }
    }
}

#[test]
fn right_programs_beside_a_larger_part_have_no_finding() {
    for size in [20.0, 70.0, 80.0] {
        // An open notch: the top stops at the lip, or goes on over it by less than a kerf.
        for gap in [10.0, 9.5] {
            for path in ways(after_square(size, plate(gap))) {
                let r = plain(&path);
                assert_eq!(rules(&r), NONE, "{size}, {gap}: {:?}", r.issues);
                assert_eq!(of(&r, Kind::Part).len(), 2, "{size}, {gap}");
            }
        }
        // The piece comes out.
        let r = plain(&after_square(size, plate(0.0)));
        assert_eq!(rules(&r), NONE, "{size}: {:?}", r.issues);
        assert_eq!(of(&r, Kind::Part).len(), 3, "{size}");
        // A plate with no notch.
        let mut full = plate(0.0);
        full.drain(1..3);
        full[0] = [25.0, 66.0];
        for path in ways(after_square(size, full)) {
            let r = plain(&path);
            assert_eq!(rules(&r), NONE, "{size}: {:?}", r.issues);
        }
    }
}

#[test]
fn loops_at_the_lips_beside_a_larger_part_have_no_finding() {
    // Loops of 3 mm in the scrap of an open notch of 10 mm, flat and steep.
    for degrees in [10.0_f64, 20.0, 45.0, 60.0] {
        let high = 40.0 + 3.0 * degrees.to_radians().tan();
        let mut path = plate(7.0);
        path[9] = [35.0, high];
        path[8] = [32.0, 40.0];
        path.splice(3..4, [[25.0, high], [28.0, 40.0]]);
        for path in ways(after_square(70.0, path)) {
            let r = plain(&path);
            let at_mouth = r.issues.iter().filter(|i| i.rule == "open-cut");
            assert_eq!(at_mouth.count(), 0, "{degrees}: {:?}", r.issues);
        }
    }
}

/// `count` plates in a row, each larger than the one before, with a notch of 10 by 15 mm that is cut first.
/// The top stops `gap` mm short. The links go 12 mm above the plates and cross no lead.
fn row(count: usize, gap: f64) -> Path {
    let (mut out, mut x) = (Vec::new(), 0.0);
    for k in 0..count {
        let (wide, a) = (30.0 + 2.0 * k as f64, x + 8.0);
        out.extend([
            [a, 52.0],
            [a, 25.0],
            [a + 10.0, 25.0],
            [a + 10.0, 40.0],
            [x + wide, 40.0],
            [x + wide, 0.0],
            [x, 0.0],
            [x, 40.0],
            [a + 10.0 - gap, 40.0],
            [a + 10.0 - gap, 52.0],
        ]);
        x += wide + 12.0;
    }
    out
}

#[test]
fn each_piece_in_a_long_row_of_plates_is_named() {
    // More plates than the four loops that were turned before.
    for path in [row(9, 2.0), turned(row(9, 2.0))] {
        let r = plain(&path);
        assert_eq!(rules(&r), ["open-cut"; 9], "{:?}", r.issues);
        let mut x = 0.0;
        for k in 0..9 {
            let place = format!("at X{:.3} Y40.000", x + 17.0);
            assert_eq!(named(&r, &place), 1, "{place}: {:?}", r.issues);
            x += 42.0 + 2.0 * f64::from(k);
        }
    }
    for gap in [0.0, 10.0] {
        let r = plain(&row(5, gap));
        assert_eq!(rules(&r), NONE, "{gap}: {:?}", r.issues);
    }
}

#[test]
fn a_strip_between_two_parts_is_no_piece() {
    // An open notch, and a larger part 2 to 5 mm beside the plate: the skeleton between them is narrow.
    for apart in [2.0, 3.0, 5.0] {
        let mut path = plate(10.0);
        path[9] = [35.0, 52.0];
        let (left, right) = (60.0 + apart, 160.0 + apart);
        path.extend([
            [100.0, 52.0],
            [100.0, 40.0],
            [right, 40.0],
            [right, -30.0],
            [left, -30.0],
            [left, 40.0],
            [100.0, 40.0],
            [100.0, 46.0],
        ]);
        for path in ways(path) {
            let r = plain(&path);
            assert_eq!(named(&r, ""), 0, "{apart}: {:?}", r.issues);
        }
    }
}

#[test]
fn it_can_be_a_tab_or_stay_beside_a_larger_part() {
    for path in [
        after_square(70.0, plate(2.0)),
        turned(after_square(70.0, plate(2.0))),
    ] {
        let tabs = |tabs| ProcessOptions {
            tabs: Some(tabs),
            ..ProcessOptions::default()
        };
        let r = with(&path, tabs(1.0));
        assert_eq!(rules(&r), NONE, "{:?}", r.issues);
        assert_eq!(r.issues.iter().filter(|i| i.rule == "tab").count(), 1);
        assert_eq!(rules(&with(&path, tabs(0.5))), ["open-cut"]);
        let stay = ProcessOptions {
            may_stay: vec![[30.0, 30.0]],
            ..ProcessOptions::default()
        };
        let r = with(&path, stay);
        assert_eq!(rules(&r), ["open-cut"], "{:?}", r.issues);
        assert!(r.issues[0].text.contains("--may-stay says that it may"));
    }
}

#[test]
fn the_box_is_no_wider_than_the_piece() {
    // From the review of #189: the top runs over itself between the two notches, X22 to X36. The piece in
    // the first notch comes out, the one from X10 to X22 stays.
    let path = vec![
        [48.0, 46.0],
        [48.0, 15.0],
        [36.0, 15.0],
        [36.0, 40.0],
        [22.0, 40.0],
        [22.0, 15.0],
        [10.0, 15.0],
        [10.0, 40.0],
        [0.0, 40.0],
        [0.0, 0.0],
        [60.0, 0.0],
        [60.0, 40.0],
        [12.0, 40.0],
        [12.0, 46.0],
    ];
    for path in [path.clone(), turned(path)] {
        let r = plain(&path);
        let place = "between X10.000 Y15.000 and X22.000 Y40.000 (mm) stays on the sheet";
        assert_eq!(named(&r, place), 1, "{:?}", r.issues);
        assert_eq!(named(&r, ""), 1, "{:?}", r.issues);
    }
}

/// A right plate of 60 by 40 mm with no notch and a square loop of `side` mm at its corner X0 Y40, after a
/// part of `size` mm. The link between the two goes `up` mm above the loop.
fn corner_loop(size: f64, side: f64, up: f64) -> Path {
    let (mid, high) = (-25.0 - 0.5 * size, 40.0 + side + up);
    vec![
        [mid, high],
        [mid, 40.0],
        [-25.0, 40.0],
        [-25.0, 40.0 - size],
        [-25.0 - size, 40.0 - size],
        [-25.0 - size, 40.0],
        [mid, 40.0],
        [mid, high],
        [30.0, high],
        [30.0, 40.0],
        [60.0, 40.0],
        [60.0, 0.0],
        [0.0, 0.0],
        [0.0, 40.0 + side],
        [-side, 40.0 + side],
        [-side, 40.0],
        [30.0, 40.0],
        [30.0, high],
    ]
}

/// The missed piece of [`plate`], cut from right to left with a lead-in from Y`lead`, and the next part on
/// the right: the link at Y`high` crosses the lead-in.
fn link_over_lead(lead: f64, high: f64) -> Path {
    let mut path = plate(2.0);
    path[0] = [35.0, lead];
    path[9] = [27.0, high];
    path.extend([
        [110.0, high],
        [110.0, 40.0],
        [150.0, 40.0],
        [150.0, -40.0],
        [70.0, -40.0],
        [70.0, 40.0],
        [110.0, 40.0],
        [110.0, 46.0],
    ]);
    path
}

#[test]
fn a_loop_at_a_corner_close_under_the_link_gets_the_warning() {
    // A known limit (#196): the plate has no notch, but the strip of the sheet between the loop and the
    // link reads as metal in one. More than 5 kerfs above the loop, the link is no lip of a notch.
    for (size, side) in [(40.0, 3.0), (80.0, 3.0), (80.0, 10.0)] {
        for up in [1.5, 3.0, 5.0, 6.0] {
            for path in ways(corner_loop(size, side, up)) {
                let r = plain(&path);
                let found = usize::from(up <= 5.0);
                assert_eq!(
                    rules(&r),
                    vec!["open-cut"; found],
                    "{side}, {up}: {:?}",
                    r.issues
                );
                assert_eq!(named(&r, ""), found, "{side}, {up}: {:?}", r.issues);
                assert!(r.pass, "{size}, {side}, {up}");
            }
        }
    }
}

#[test]
fn a_link_over_the_lead_in_hides_the_piece_at_any_height() {
    // A known limit (#196): only the slug between the leads has a warning, which does not name the piece.
    // When the lead-in starts at the height of the link, that warning is missing too.
    for (high, rule) in [
        (42.0, "leads-cross"),
        (60.0, "leads-cross"),
        (80.0, "pierce-near-edge"),
    ] {
        let r = plain(&link_over_lead(80.0, high));
        assert_eq!(rules(&r), [rule], "{high}: {:?}", r.issues);
        assert!(r.pass, "{high}");
    }
}

#[test]
fn a_piece_on_metal_that_is_cut_off_itself_has_no_message() {
    // Known limits: the piece does not come out, but what it hangs on is no part of the sheet any more, or
    // no metal is left on the other side of the mouth.
    // The link to the next part goes back over the lead-in, 4 mm above the mouth, and cuts a slug off there.
    let mut crossed = plate(2.0);
    crossed[9] = [27.0, 44.0];
    crossed.push([70.0, 44.0]);
    // The larger part is 1 mm beside the plate, a kerf, and the link closes the skeleton above the plate.
    let mut beside = plate(2.0);
    beside[9] = [27.0, 57.0];
    beside.extend([
        [-41.0, 57.0],
        [-41.0, 36.0],
        [-1.0, 36.0],
        [-1.0, -44.0],
        [-81.0, -44.0],
        [-81.0, 36.0],
        [-41.0, 36.0],
        [-41.0, 42.0],
    ]);
    for path in [crossed, beside] {
        let r = plain(&path);
        assert_eq!(named(&r, ""), 0, "{:?}", r.issues);
        assert!(r.pass, "{:?}", r.issues);
    }
}
