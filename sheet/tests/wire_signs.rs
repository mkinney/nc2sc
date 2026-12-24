//! Wire EDM programs (#28): a block that the program itself switches off, words after a `;`, and a work offset
//! that comes late.
//! Provenance: our own programs; the codes from data/ncfacts/sodick-edm.jsonl.

mod wire_common;

use nc2sc_sheet::run;
use wire_common::*;

#[test]
fn a_block_that_g11_switches_off_is_an_error() {
    let die = opening(0.0, "G41");
    for slash in ["/Y-5.", "(a) /Y-5.", " / Y-5."] {
        let one = die.replace("\nY-5.", &format!("\n{slash}"));
        assert!(one != die);
        let r = go(&one);
        let all = (errors(&r), warnings(&r));
        assert_eq!(all, (vec![], vec!["optional-block"]), "{slash}");
        for on in ["G11\n", "G011\n", "G12\nG11\n"] {
            let r = go(&format!("{on}{one}"));
            assert_eq!(errors(&r), ["optional-block"], "{on}{slash}");
        }
        let r = go(&format!("G11\nG12\n{one}"));
        assert_eq!(errors(&r), Vec::<&str>::new(), "{slash}: {:?}", r.issues);
    }
    // A stop, and the end of the wire.
    for line in ["/M00", "/T90"] {
        let r = go(&format!("G11\n{die}{line}\n"));
        assert_eq!(errors(&r), ["optional-block"], "{line}: {:?}", r.issues);
    }
    clean(&go(&format!("G11\n(1/2 INCH)\n{die}")));
}

#[test]
fn words_after_a_semicolon_are_an_error() {
    let die = opening(0.0, "G41");
    clean(&go(&die.replace('\n', ";\n")));
    clean(&go(&die.replace('\n', "; (NOTE)\n")));
    for (from, to) in [
        ("\nC001", "\nC001; G51 A1."),
        ("\nY5.", "\nY5.; X-9. Y5.;"),
        ("\nT91", "\n;T91 NOW\nT91"),
    ] {
        let r = go(&die.replacen(from, to, 1));
        assert_eq!(errors(&r), ["not-interpreted"], "{to}: {:?}", r.issues);
    }
}

#[test]
fn a_first_work_offset_after_a_move_is_an_error() {
    let go = |text: &str| {
        let text = format!("G21 G90\n{text}T90\nM02\n");
        run(&text, "wire.nc", &config()).unwrap().report
    };
    let (a, b) = (opening(0.0, "G41"), opening(20.0, "G41"));
    clean(&go(&a));
    clean(&go(&format!("G55\n{a}")));
    for text in [
        format!("{a}M00\nT90\nG55\n{b}"),
        a.replace("X-5.", "G55 X-5."),
        a.replace("\nT91", "\nG55\nT91"),
    ] {
        let r = go(&text);
        assert_eq!(errors(&r), ["work-offsets"], "{text}: {:?}", r.issues);
    }
}
