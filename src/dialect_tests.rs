//! Tests of `dialect.rs`: the control names and the arc radius rule. Provenance: our own numbers.

use super::*;

#[test]
fn names_resolve() {
    for n in NAMES.split(", ") {
        assert_eq!(Dialect::by_name(n).unwrap().name, n);
    }
    assert!(Dialect::by_name("Haas").is_ok());
    assert!(Dialect::by_name("OSP").is_ok());
    assert!(Dialect::by_name("840D").is_ok());
    assert!(Dialect::by_name("heidenhain").is_err());
}

#[test]
fn linuxcnc_radius_rule() {
    let r = RadiusRule {
        max_mm: 0.5,
        abs_mm: 0.005,
        rel: 0.001,
        inch_mm: None,
    };
    for inch in [false, true] {
        assert!(!r.refuses(10.0, 10.004, inch));
        assert!(!r.refuses(10.0, 10.009, inch)); // 0.009 < 0.1 % of 10 mm
        assert!(r.refuses(10.0, 10.02, inch));
        assert!(r.refuses(1000.0, 1000.6, inch));
    }
}

#[test]
fn rounding_allowance_is_fixed_and_tiny_against_the_limit() {
    // Tormach: 0.002 mm metric, 0.0002 in (0.00508 mm) inch.
    let r = RadiusRule {
        max_mm: 0.002,
        abs_mm: 0.002,
        rel: 0.0,
        inch_mm: Some(0.00508),
    };
    // The allowance is 2e-9 mm metric, 5.08e-9 mm inch, at any radius: within it passes,
    // twice it is refused, small arc or one at the coordinate cap.
    for r0 in [0.1, 10.0, 999_999.0] {
        assert!(!r.refuses(r0, r0 + 0.002 + 1e-9, false), "{r0}");
        assert!(r.refuses(r0, r0 + 0.002 + 4e-9, false), "{r0}");
        assert!(!r.refuses(r0, r0 + 0.00508 + 2e-9, true), "{r0}");
        assert!(r.refuses(r0, r0 + 0.00508 + 1e-8, true), "{r0}");
        // Clearly over (0.003 mm, 0.0003 in) is refused.
        assert!(r.refuses(r0, r0 + 0.003, false));
        assert!(r.refuses(r0, r0 + 0.0003 * 25.4, true));
    }
}
