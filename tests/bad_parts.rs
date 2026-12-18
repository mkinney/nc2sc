//! Bad parts and bad programs that must not pass: a gouge whose floor is near another model
//! surface, a stock that cannot hold the model, a home move with the tool down in the stock and
//! numbers without a decimal point; and the usual safe-start line, which must pass.

mod common;

use common::{block, config, facing, rules, run};
use gcode_sim::model::Model;
use gcode_sim::{Outcome, StockSpec};

const HEAD: &str = "G21 G90 G17\nT1 M6\nM3\nG0 X0. Y0. Z5.\n";

/// The whole stock as the model.
fn full() -> Model {
    block([-20.0, -20.0, -10.0], [20.0, 20.0, 0.0])
}

fn has(o: &Outcome, rule: &str) -> bool {
    rules(o).iter().any(|r| r.0 == rule)
}

#[test]
fn a_slot_fails_at_each_depth() {
    for z in [-0.1, -5.0, -9.9, -9.97, -10.0] {
        let p = format!("G21 G90\nT1 M6\nM3\nG0 X-10 Y0 Z5\nG1 Z{z} F100\nG1 X10\nG0 Z5\n");
        let o = run("linuxcnc", &p, Some(&full()));
        let d = o.deviation.as_ref().unwrap();
        assert_eq!(o.report.errors, 0, "{:?}", o.report.issues);
        assert!(!d.pass && !o.report.pass, "Z{z}");
        // The slot is 6 mm wide and 26 mm long.
        assert!(d.overcut_columns > 13_000, "Z{z}: {}", d.overcut_columns);
        assert!(d.max_overcut.amount_mm >= 0.1 - 1e-6, "Z{z}");
    }
}

#[test]
fn a_layer_of_the_model_cut_away_fails() {
    // A slab over a gap over a slab: the program faces the upper slab away. The thin one is
    // thicker than the tolerance, but its middle is not.
    for lo in [-3.0, -0.08] {
        let mut tris = block([-20.0, -20.0, lo], [20.0, 20.0, 0.0]).tris;
        tris.extend(block([-20.0, -20.0, -10.0], [20.0, 20.0, -6.0]).tris);
        let model = Model::new(tris).unwrap();
        let o = run("linuxcnc", &facing(-6.0), Some(&model));
        let d = o.deviation.as_ref().unwrap();
        assert!(!d.pass, "{lo}");
        // All but the outer ring of columns, which is half a cell from the side.
        assert!(d.overcut_columns >= 399 * 399, "{lo}");
    }
    // Through a sheet: the empty column counts with the thickness of the sheet too.
    let mut cfg = config("linuxcnc");
    cfg.stock = StockSpec::Size([40.0, 40.0, 0.08]);
    let sheet = block([-20.0, -20.0, -0.08], [20.0, 20.0, 0.0]);
    let p = "G21 G90\nT1 M6\nM3\nG0 X0 Y0 Z5\nG1 Z-1 F100\nG0 Z5\n";
    let o = gcode_sim::run(p, "t.nc", Some(&sheet), &cfg).unwrap();
    assert!(!o.report.pass);
}

#[test]
fn a_correct_pocket_still_passes() {
    // A 20 x 16 pocket, 3 deep, as four blocks round a floor block; the slot tool is 6 mm, so the
    // pocket is cut as a frame and the corners have the tool radius (material left there only).
    let boxes = [
        ([-20.0, -20.0, -10.0], [-10.0, 20.0, 0.0]),
        ([10.0, -20.0, -10.0], [20.0, 20.0, 0.0]),
        ([-10.0, -20.0, -10.0], [10.0, -8.0, 0.0]),
        ([-10.0, 8.0, -10.0], [10.0, 20.0, 0.0]),
        ([-10.0, -8.0, -10.0], [10.0, 8.0, -3.0]),
    ];
    let tris = boxes.iter().flat_map(|b| block(b.0, b.1).tris).collect();
    let model = Model::new(tris).unwrap();
    let p = "G21 G90\nT1 M6\nM3\nG0 X-7 Y-5 Z5\nG1 Z-3 F100\nG1 X7\nG1 Y5\nG1 X-7\nG1 Y-5\nG1 Y0\nG1 X7\nG0 Z5\n";
    let o = run("linuxcnc", p, Some(&model));
    let d = o.deviation.as_ref().unwrap();
    assert_eq!(d.overcut_columns, 0);
    assert!(d.max_overcut.amount_mm < 1e-6, "{:?}", d.max_overcut);
}

#[test]
fn a_stock_smaller_than_the_model_fails() {
    let mut cfg = config("linuxcnc");
    let p = "G21\nM30\n";
    let go = |cfg: &gcode_sim::Config, m: &Model| gcode_sim::run(p, "t.nc", Some(m), cfg).unwrap();
    assert!(go(&cfg, &full()).report.pass);
    for size in [[20.0, 20.0, 10.0], [39.8, 40.0, 10.0], [40.0, 40.0, 9.0]] {
        cfg.stock = StockSpec::Size(size);
        let o = go(&cfg, &full());
        assert!(has(&o, "model-outside-stock") && !o.report.pass, "{size:?}");
    }
    // A wrong model offset.
    let mut moved = full();
    moved.place(1.0, [5.0, 0.0, 0.0]);
    cfg.stock = StockSpec::Size([40.0, 40.0, 10.0]);
    assert!(has(&go(&cfg, &moved), "model-outside-stock"));
    // Within the tolerance is no error.
    cfg.stock = StockSpec::Size([39.96, 40.0, 10.0]);
    assert!(!has(&go(&cfg, &full()), "model-outside-stock"));
}

#[test]
fn a_home_move_with_the_tool_down_fails() {
    let down = format!("{HEAD}G1 Z-3. F100.\n");
    for (control, line) in [
        ("haas", "G53 G0 X0. Y0."),
        ("haas", "G28 X0. Y0."),
        ("haas", "G91 G28 X0. Y0."),
        ("haas", "G28"),
        ("linuxcnc", "G30"),
        ("linuxcnc", "G53 G0 X0 Y0 Z0"),
        ("centroid", "G28 X0 Y0"),
    ] {
        let o = run(control, &format!("{down}{line}\nM30\n"), None);
        assert!(
            rules(&o).contains(&("low-home-move", 6)),
            "{control} {line}"
        );
        assert!(!o.report.pass, "{control} {line}");
    }
    for (control, line) in [
        ("haas", "G53 G0 Z0.\nG53 G0 X0. Y0."),
        ("haas", "G91 G28 Z0.\nG28 X0. Y0."),
        ("haas", "G0 Z5.\nG28"),
        ("centroid", "G28"), // Z goes up first
    ] {
        let o = run(control, &format!("{down}{line}\nM30\n"), None);
        assert!(o.report.pass, "{control} {line}: {:?}", o.report.issues);
    }
}

#[test]
fn the_safe_start_line_passes() {
    let cut = "S5000 M3\nG90 G0 X0. Y0.\nG43 H1 Z5.\nG1 Z-3. F100.\nG0 Z5.\n";
    for control in ["fanuc", "haas", "linuxcnc"] {
        let p = format!(
            "G21 G17\nG91 G28 Z0.\nT1 M6\nG91 G28 Z0.\n{cut}G91 G28 Z0.\nG28 X0. Y0.\nM30\n"
        );
        let o = run(control, &p, None);
        assert!(o.report.pass, "{control}: {:?}", o.report.issues);
        assert!(o.report.run.removed_mm3 > 80.0);
    }
    // Any other incremental move from an unknown position is still an error.
    for line in ["G91 G28 Z1.", "G91 G1 Z0. F100."] {
        let o = run("fanuc", &format!("G21\n{line}\nM30\n"), None);
        assert!(has(&o, "position") && !o.report.pass, "{line}");
    }
}

#[test]
fn a_number_without_a_decimal_point_fails_on_fanuc_and_haas() {
    for (line, ok) in [
        ("G1 Z-5 F100.", false),
        ("G1 Z-5. F100", true),
        ("G1 Z-1. F100.\nG3 X0. Y0. I5 J0", false),
        ("G1 Z-1. F100.\nG2 X5. Y5. R5", false),
        ("G1 Z-1. F100.\nG1 X0 Y0", true), // zero is zero in each unit
    ] {
        let p = format!("{HEAD}{line}\nG0 Z5.\nM30\n");
        for control in ["fanuc", "haas"] {
            let o = run(control, &p, None);
            assert_eq!(!has(&o, "no-decimal-point"), ok, "{control} {line}");
            assert_eq!(o.report.pass, ok, "{control} {line}");
        }
        assert!(run("linuxcnc", &p, None).report.pass, "{line}");
    }
    // The repeat count of a FANUC cycle is a count, not a length.
    let p =
        "G21 G90 G17\nT4 M6\nM3\nG0 X0. Y0. Z5.\nG91 G99 G81 X-5. R-4. Z-3. K3 F100.\nG80\nM30\n";
    let o = run("fanuc", p, None);
    assert!(o.report.pass, "{:?}", o.report.issues);
}

/// The programs that CamCraft posts for its test part use none of the refused forms.
#[test]
fn the_reference_programs_have_no_error() {
    let dir = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../support/testpart/reference"
    );
    for control in ["linuxcnc", "haas", "fanuc"] {
        let text = std::fs::read_to_string(format!("{dir}/{control}/{control}.nc")).unwrap();
        let mut cfg = config(control);
        cfg.tools.clear(); // the shapes come from the tool comments of the program
        cfg.resolution = 0.5;
        cfg.stock = StockSpec::Box(gcode_sim::dexel::Stock {
            min: [0.0, 0.0, -25.0],
            max: [51.0, 51.0, 0.0],
        });
        let o = gcode_sim::run(&text, control, None, &cfg).unwrap();
        assert_eq!(o.report.errors, 0, "{control}: {:?}", o.report.issues);
        assert!(o.report.run.cutting_moves > 20, "{control}");
    }
}

#[test]
fn the_x_of_a_dwell_is_no_move() {
    for control in ["fanuc", "centroid"] {
        let p = format!("{HEAD}G1 Z-1. F100.\nG4 X10\nG0 Z5.\nM30\n");
        let o = run(control, &p, None);
        assert!(o.report.pass, "{control}: {:?}", o.report.issues);
        assert_eq!(common::h(&o.dexel, 5.0, 0.0), 0.0, "{control}");
        let o = run(control, &p.replace("G4 X10", "G4 X1. Y5."), None);
        assert!(!o.report.pass, "{control}");
    }
}
