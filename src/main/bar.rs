//! The options of a bar in a rotary axis (#13). Provenance: our own code.

use gcode_sim::catalog::{t, tr};
use gcode_sim::rotary::{Bar, Round, Setup, Side, numbers};

#[derive(Default)]
pub struct Given {
    bar: Option<Bar>,
    ends: Option<[f64; 2]>,
    line: Option<[f64; 2]>,
    chuck: Option<Round>,
    tailstock: Option<Round>,
    a90_top: Option<Side>,
    nose: Option<f64>,
    through: Option<f64>,
    /// The first option that was given.
    first: Option<String>,
}

fn two(s: &str) -> Result<[f64; 2], String> {
    match numbers(s)?[..] {
        [a, b] => Ok([a, b]),
        _ => Err(t("main_bar.takes_two").into()),
    }
}

fn one(s: &str) -> Result<f64, String> {
    match numbers(s)?[..] {
        [v] => Ok(v),
        _ => Err(t("main_bar.takes_one").into()),
    }
}

impl Given {
    /// The option is one of a bar.
    pub fn knows(arg: &str) -> bool {
        matches!(
            arg,
            "--bar"
                | "--bar-x"
                | "--a-line"
                | "--chuck"
                | "--tailstock"
                | "--a90-top"
                | "--spindle-nose"
                | "--through"
        )
    }

    pub fn set(&mut self, arg: &str, v: &str) -> Result<(), String> {
        let said = |e: String| format!("{arg}: {e}");
        self.first.get_or_insert_with(|| arg.into());
        match arg {
            "--bar" => self.bar = Some(Bar::parse(v).map_err(said)?),
            "--bar-x" => self.ends = Some(two(v).map_err(said)?),
            "--a-line" => self.line = Some(two(v).map_err(said)?),
            "--chuck" => self.chuck = Some(Round::parse(v).map_err(said)?),
            "--tailstock" => self.tailstock = Some(Round::parse(v).map_err(said)?),
            "--a90-top" => self.a90_top = Some(Side::parse(v).map_err(said)?),
            "--spindle-nose" => self.nose = Some(one(v).map_err(said)?),
            _ => self.through = Some(one(v).map_err(said)?),
        }
        Ok(())
    }

    /// The bar, when one is given. `other` is an option of the run that a bar cannot have.
    pub fn setup(self, other: Option<&str>) -> Result<Option<Setup>, String> {
        let Some(first) = self.first else {
            return Ok(None);
        };
        let Some(bar) = self.bar else {
            return Err(tr!("main_bar.needs_bar", arg = first));
        };
        if let Some(arg) = other {
            return Err(tr!("main_bar.not_with_bar", arg = arg));
        }
        let ends = self.ends.ok_or(t("main_bar.needs_ends"))?;
        let setup = Setup {
            line: self.line.unwrap_or_default(),
            chuck: self.chuck,
            tailstock: self.tailstock,
            a90_top: self.a90_top,
            nose: self.nose,
            through: self.through.unwrap_or_default(),
            ..Setup::new(bar, ends)
        };
        setup.check()?;
        Ok(Some(setup))
    }
}
