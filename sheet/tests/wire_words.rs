//! The words of a wire EDM program (#28): a wire that leans, and each word that is not read, is an
//! error; the head of a program, G92, G91 and the units are read.
//! Provenance: our own programs; the codes from data/ncfacts/sodick-edm.jsonl.

mod wire_common;

use std::path::Path;

use gcode_sim::issue::Units;
use nc_lint::token::parse_code;
use nc2sc_sheet::codes::Jet;
use nc2sc_sheet::pieces::Kind;
use nc2sc_sheet::process::ProcessOptions;
use nc2sc_sheet::run;
use nc2sc_sheet::wire::codes::{LN2W, MARK25};
use wire_common::*;

#[test]
fn each_code_of_a_table_has_a_page_checked_fact() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../data/ncfacts/sodick-edm.jsonl");
    let facts = ncfacts::load_file(&path).unwrap();
    for table in [&MARK25, &LN2W] {
        let known: Vec<_> = facts
            .iter()
            .filter(|f| f.qualifier == table.manual)
            .filter_map(|f| parse_code(&f.subject).ok())
            .collect();
        for (code, act) in table.acts {
            let name = table.name;
            assert!(
                known.contains(code),
                "{name}: {code:?} ({act:?}) has no fact"
            );
        }
    }
}

#[test]
fn an_option_of_another_process_is_refused_and_not_dropped() {
    let program = format!("G21 G90\nG54\n{}T90\nM02\n", opening(0.0, "G41"));
    let with = |p: ProcessOptions| {
        let mut cfg = config();
        cfg.process = p;
        run(&program, "wire.nc", &cfg)
    };
    assert!(with(ProcessOptions::default()).unwrap().report.pass);
    let jet = Jet {
        water: Some([10, 11]),
        abrasive: None,
    };
    let all = [
        ProcessOptions {
            tabs: Some(0.5),
            ..Default::default()
        },
        ProcessOptions {
            cut_power: Some(100.0),
            ..Default::default()
        },
        ProcessOptions {
            may_stay: vec![[1.0, 1.0]],
            ..Default::default()
        },
        ProcessOptions {
            jet,
            ..Default::default()
        },
    ];
    for p in all {
        assert!(
            with(p.clone()).unwrap_err().contains("sodick-mark25"),
            "{p:?}"
        );
    }
}

#[test]
fn a_wire_that_leans_is_one_error_with_a_clear_text() {
    let with =
        |words: &str| go(&opening(0.0, "G41").replace("C001\n", &format!("C001\n{words}\n")));
    for words in [
        "G51 A1.5", "G52 A.5", "G51", "G74", "G141", "G142", "U0.5", "V-1.", "U1. V1.",
    ] {
        let r = with(words);
        assert_eq!(errors(&r), ["taper"], "{words}: {:?}", r.issues);
        let text = &r.issues[0].text;
        assert!(text.contains("taper or four-axis"), "{text}");
        assert!(!r.pass);
    }
    for words in ["G50", "G51 A0.", "U0. V0.", "G75", "G140", "TP0.", "TN20."] {
        clean(&with(words));
    }
    // In each block of a contour, and still one error.
    let r = go(&opening(0.0, "G41").replace("\nX", "\nU1. X"));
    assert_eq!(errors(&r), ["taper"]);
    let root = env!("CARGO_MANIFEST_DIR");
    let text = std::fs::read_to_string(format!("{root}/../tests/fixtures/wire/edm_test_taper.nc"));
    let mut cfg = config();
    cfg.control = "sodick-ln2w".into();
    cfg.sheet = None;
    cfg.kerf = Some(0.33);
    cfg.offset_path = true;
    cfg.wire.units = Some(Units::Mm);
    let r = run(&text.unwrap(), "taper", &cfg).unwrap().report;
    assert_eq!(errors(&r), ["taper"], "{:?}", r.issues);
}

#[test]
fn what_is_not_read_is_an_error() {
    let with =
        |words: &str| go(&opening(0.0, "G41").replace("C001\n", &format!("C001\n{words}\n")));
    for words in [
        "G05",
        "G06",
        "G08",
        "G26 RA90.",
        "G28",
        "G30",
        "G80X-",
        "G97 X0.",
        "G959",
        "M05",
        "M06",
        "M98 P0010",
        "M99",
        "M30",
        "Q1234",
        "QOVAL(1.,2.)",
        "FLAG3D0500",
        "FLAG7D",
        "T70",
        "F2.",
        "S1",
        "D1",
        "G41.1 H001",
        "H002",
        "A1.",
        "I1.",
        "#1=5",
        "G126",
    ] {
        let r = with(words);
        assert!(!errors(&r).is_empty(), "{words}: {:?}", r.issues);
    }
    for (from, to, rule) in [
        ("G01 X5. Y0.", "G01 X5. Y0. R1.", "not-interpreted"),
        ("G01 X5. Y0.", "G01 X+H001 Y0.", "not-interpreted"),
        ("G01 X5. Y0.", "G00 G01 X5. Y0.", "modal-group"),
        ("T91\n", "T91 X1.\n", "order-not-known"),
        ("G41 H001", "G41", "wire-offset"),
        ("G41 H001", "G41 H077", "wire-offset"),
        ("G41 H001", "G41 H001\nG42 H001", "wire-offset"),
        ("G40 X0", "G40\nX0", "wire-offset"),
        ("G40 X0", "G00 X0", "wire-offset"),
        ("\nX5.\nY0.", "\nX5.\nG92 X0. Y0.\nY0.", "work-offsets"),
    ] {
        let program = opening(0.0, "G41");
        assert!(program.contains(from), "{from:?}: {program}");
        let r = go(&program.replacen(from, to, 1));
        assert!(errors(&r).contains(&rule), "{to:?}: {:?}", r.issues);
    }
}

#[test]
fn the_head_of_a_program_and_the_words_that_move_nothing_are_read() {
    let head = "( ON OFF IP HRP )\nC001 = 003 014 2215 000 243 +013.0\nH001 = +000000870\nQ_AIC(2,1,0.5,2.0,0)\nFLAG2D1\nG29\nT94 T84\nT96\nG14\n";
    clean(&go(&format!("{head}{}", opening(0.0, "G41"))));
    // A dwell has a time in X, not a place.
    clean(&go(
        &opening(0.0, "G41").replace("\nY5", "\nG04 X3.\nG01 Y5")
    ));
    let r = go(&format!("/{}", opening(0.0, "G41")));
    assert_eq!(warnings(&r), ["optional-block"]);
}

#[test]
fn g92_and_g91_give_the_same_opening() {
    // The wire is threaded by hand where it stands.
    let text =
        "G92 X0. Y0.\nC001\nG91\nG41 H001\nG01 X5.\nY5.\nX-10.\nY-10.\nX10.\nY5.\nG40 X-5.\n";
    let r = go(text);
    clean(&r);
    assert!(r.issues.iter().any(|i| i.rule == "threaded-by-hand"));
    let same = go(&opening(0.0, "G41"));
    near(
        pieces(&r, Kind::Sheet)[0].area_mm2,
        pieces(&same, Kind::Sheet)[0].area_mm2,
        1e-6,
    );
    // No place to start from.
    let r = go(&text.replace("G92 X0. Y0.\n", ""));
    assert!(errors(&r).contains(&"position"), "{:?}", r.issues);
}

#[test]
fn the_unit_is_a_word_on_one_control_and_an_option_on_the_other() {
    let blocks = opening(0.0, "G41");
    let bare = |cfg: &nc2sc_sheet::Config, first: &str| {
        run(&format!("{first}G90\n{blocks}T90\nM02\n"), "u", cfg)
            .unwrap()
            .report
    };
    let mut cfg = config();
    assert_eq!(errors(&bare(&cfg, "")), ["no-units"]);
    cfg.wire.units = Some(Units::Mm);
    clean(&bare(&cfg, ""));
    assert_eq!(errors(&bare(&cfg, "G20\n"))[0], "no-units");
    cfg.control = "sodick-ln2w".into();
    clean(&bare(&cfg, ""));
    assert!(errors(&bare(&cfg, "G21\n")).contains(&"not-interpreted"));
    // Inches: an opening of 0.4 in.
    let text = "G90\nG00 X0. Y0.\nT91\nC001\nG41 H001\nG01 X.2 Y0.\nY.2\nX-.2\nY-.2\nX.2\nY0.\nG40 X0.\nT90\nM02\n";
    let r = run(text, "inch", &inch()).unwrap().report;
    clean(&r);
    near(
        pieces(&r, Kind::Sheet)[0].area_mm2,
        3600.0 - 10.16 * 10.16,
        0.3,
    );
}

#[test]
fn a_full_circle_is_doubtful_and_an_arc_needs_its_centre() {
    let circle = |arc: &str| {
        go(&format!(
            "G00 X0. Y0.\nT91\nC001\nG41 H001\nG01 X5. Y0.\n{arc}\nG40 G01 X0. Y0.\n"
        ))
    };
    clean(&circle("G03 X-5. Y0. I-5. J0.\nX5. Y0. I5. J0."));
    assert_eq!(warnings(&circle("G03 X5. Y0. I-5. J0.")), ["full-circle"]);
    assert!(errors(&circle("G03 X-5. Y0.\nX5. Y0. I5. J0.")).contains(&"arc"));
    assert!(errors(&circle("G03 X-5. Y0. I-4.9 J0.\nX5. Y0. I5. J0.")).contains(&"arc-radius"));
}
