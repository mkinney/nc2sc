//! Cancel works during the cut, not only before and after it.
//! Provenance: our own programs.

mod common;

use nc2sc_convert::{Host, Refusal, cut, options};
use serde_json::json;

/// Cancels at the first question after the cut has begun.
#[derive(Default)]
struct Impatient {
    seen: Vec<f32>,
}

impl Host for Impatient {
    fn write(&mut self, _bytes: &[u8]) -> Result<(), Refusal> {
        panic!("a cancelled run writes nothing");
    }

    fn progress(&mut self, fraction: f32, _message: &str) {
        self.seen.push(fraction);
    }

    fn cancelled(&mut self) -> bool {
        self.seen.last().is_some_and(|f| *f > 0.4)
    }
}

#[test]
fn cancel_ends_the_cut_before_its_last_move() {
    let opts = options::parse(&json!({
        "control": "fanuc", "stock": "100,100,20", "tools": "1 ball 20", "cell_mm": 0.2,
    }))
    .unwrap();
    let mut host = Impatient::default();
    let done = cut(&common::surface(20), "a.nc", &opts, &mut host);
    assert!(matches!(done, Err(Refusal::Cancelled)));
    let last = *host.seen.last().unwrap();
    assert!(last > 0.4 && last < 0.5, "{:?}", host.seen);
}
