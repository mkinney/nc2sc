//! The numbered macro variables (`#1`) of the controls that have them: which numbers a program may
//! use, how a formula is written, and the values during a run (#10).
//! Provenance: the ncfacts claims named in [`rules`], and for FANUC those of CamCraftLabs
//! `fanuc-macro-b`, which #10 names; in our own words; our own code.

use std::cell::Cell;
use std::collections::HashMap;
use std::ops::RangeInclusive;

use crate::block_skip::Switches;
use crate::catalog::tr;
use crate::dialect::Control;
use crate::functions::{self, Names};

/// What a control allows. What no page gives is `false`, and then an error in a program.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Rules {
    /// The variables for free use. Any other number is of the system, or has a fixed use.
    pub user: &'static [RangeInclusive<u32>],
    /// Those of them that an option of the control gives, or takes for itself: a warning.
    pub option: &'static [RangeInclusive<u32>],
    /// The id of the text of that warning.
    pub option_text: &'static str,
    /// `* /` go before `+ -`. Else a formula that mixes them needs brackets.
    pub precedence: bool,
    /// Equal operators go from the left. Else one after `-` or `/` needs brackets.
    pub from_left: bool,
    /// `+ - *` may stand outside brackets after `=`.
    pub bare: bool,
    /// A minus sign before a variable or a bracket (`X-#1`).
    pub minus: bool,
    /// The number of a variable may be a formula (`#[#1+1]`).
    pub indirect: bool,
    /// ... and a variable (`##1`).
    pub double: bool,
    /// The numbers that name the same variable as the number 10000 below them.
    pub two_names: &'static [RangeInclusive<u32>],
    /// The most brackets inside each other.
    pub depth: usize,
    /// The functions of a formula (#205).
    pub functions: Names,
    /// A page gives the range of the angle of ACOS and ATAN, and ATAN with two values.
    pub angle_ranges: bool,
    pub rounding: Rounding,
    /// For the report: what is taken, with document and page.
    pub source: &'static str,
}

/// What the control does with the value of a variable in a length word.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Rounding {
    No,
    /// To 0.001 mm or 0.0001 inch, an angle to 0.001 degree.
    Yes,
    /// The same, but the step is a setting of the control.
    BySetting,
}

/// Most brackets inside each other where no page gives a limit: a bound of the simulation.
const MAX_DEPTH: usize = 20;

/// The local variables of LinuxCNC and PathPilot: the values of an `o100 call`.
const LOCALS: RangeInclusive<u32> = 1..=30;

/// Those of a G65 on FANUC (B-63944EN/02 p.384), Haas (96-8210 p.307) and Centroid (p.234).
const MACRO_LOCALS: RangeInclusive<u32> = 1..=33;

/// The numbers of Haas that have a second, older name, 10000 lower: #10100 is #100 (96-8210 p.308,
/// p.309). The others from #10000 to #10999 have one name.
const HAAS_TWO_NAMES: &[RangeInclusive<u32>] = &[
    10_100..=10_199,
    10_500..=10_549,
    10_600..=10_699,
    10_800..=10_999,
];

/// The variables of Haas for probe values, when the probe option is installed.
const HAAS_PROBE: RangeInclusive<u32> = 147..=199;

/// The rules of a control, or `None`: a variable is then an error.
pub(crate) fn rules(c: Control) -> Option<Rules> {
    let strict = Rules {
        user: &[],
        option: &[],
        option_text: "",
        precedence: false,
        from_left: false,
        bare: false,
        minus: false,
        indirect: false,
        double: false,
        two_names: &[],
        depth: MAX_DEPTH,
        functions: &[],
        angle_ranges: false,
        rounding: Rounding::No,
        source: "",
    };
    Some(match c {
        Control::Fanuc => Rules {
            user: &[1..=33, 100..=199, 500..=999],
            option: &[150..=199, 550..=999],
            option_text: "variables.option_fanuc",
            precedence: true,
            bare: true,
            indirect: true,
            depth: 5,
            functions: functions::FANUC,
            angle_ranges: true,
            rounding: Rounding::BySetting,
            source: "FANUC Series 30i/31i/32i-MODEL A User's Manual B-63944EN/02 (PDF pages): variables #1-#33, #100-#199 and #500-#999 p.384 (#150-#199 and #550-#999 only with the 600-variable option), #[formula] p.383, a value needs no decimal point p.385 and p.445, and is rounded in a word p.385 (the angle R of G68 to 0.001 degree: B-64694EN-2/01 p.199); operators p.445, * and / before + and -, 5 levels of brackets p.449; functions p.445 to p.448, angles in degrees p.446, FIX near a whole number p.450; / divides only in brackets p.509; M98 keeps the local variables p.464; G65 P with L from 1 to 999999999 p.465, its letters set the variables of the macro p.465, G65 before them p.466, a value with no decimal point depends on settings p.467, each macro has its own #1-#33 p.471; GOTO n p.456, not into a loop p.458, IF p.459, EQ NE GT GE LT LE p.460, WHILE, DO 1 to 3 and END p.461 to p.463",
            ..strict
        },
        Control::Haas => Rules {
            user: &[
                1..=33,
                100..=199,
                500..=549,
                600..=699,
                800..=999,
                10_000..=10_549,
                10_600..=10_999,
            ],
            option: &[HAAS_PROBE],
            option_text: "variables.option_haas",
            two_names: HAAS_TWO_NAMES,
            minus: true,
            indirect: true,
            functions: functions::HAAS,
            rounding: Rounding::Yes,
            source: "Haas Mill Operator's Manual, Next Generation Control, 96-8210: variables #1-#33 p.307, #100-#199 p.308 (#147-#199 are for probe values when the probe option is installed p.309), #500-#549, #600-#699 and #800-#999 p.309, #10000-#10999 p.314 (#10550-#10599 are not read), #10100 and #100 are one variable p.308, and so are the others with an older name p.309, #[formula] p.328; formulas are in brackets p.335, operators p.334, functions with angles in degrees p.331, FIX and ROUND p.332, a whole number may be a little less or more p.301; in a word also with a minus sign, rounded to 3 decimals in mm and 4 in inch p.330, an angle to 3 p.332 and p.397; M97 and M98 keep the local variables p.308; G65 P with L p.345, its letters set the variables of the macro p.304 and p.305, a value with no decimal point p.306, each macro has its own #1-#33, which a repeat keeps p.307; EQ NE GT LT GE LE p.333, GOTO n p.337, IF p.340, WHILE, DO 1 to 3 and END, and no jump into a loop p.341",
            ..strict
        },
        Control::Centroid => Rules {
            user: &[1..=33, 100..=159],
            source: "Centroid CNC12 Milling Machine Operators Manual: variables #1-#33 and #100-#159 p.197, formulas in brackets, anywhere a number may be p.195; M98 keeps the local variables p.233; G65 P with L, L0 skips it p.255, its letters set the variables of the macro p.197, each macro has its own #1-#33 p.233 and p.234",
            ..strict
        },
        Control::LinuxCnc => Rules {
            user: &[1..=30, 31..=5000],
            precedence: true,
            from_left: true,
            indirect: true,
            double: true,
            source: "LinuxCNC Documentation (PDF): parameters #1-#30 p.914 and #31-#5000 p.912, ##n and #[formula] p.912; formulas in brackets, * and / before + and -, equal ones from the left p.919; a word takes a parameter or a formula p.929; O Codes: call sets #1 to #30 and gives them back, M98 keeps them",
            ..strict
        },
        Control::Tormach => Rules {
            user: &[1..=30, 31..=5000],
            precedence: true,
            from_left: true,
            indirect: true,
            double: true,
            source: "Tormach Knowledge Base: Programming - 1100MX: parameters #1-#30 and #31-#5000 p.24, ##n and #[formula] p.23; * and / before + and -, equal ones from the left p.25; a word takes a parameter or a formula in brackets p.2; CNC Programming Subroutines Reference p.1: call sets #1 to #30 and gives them back",
            ..strict
        },
        Control::Grbl
        | Control::GrblHal
        | Control::Mach3
        | Control::Mach4
        | Control::Mazak
        | Control::Okuma
        | Control::Sinumerik => return None,
    })
}

impl Rules {
    /// The number that the value of `#n` is kept under.
    pub fn slot(&self, n: u32) -> u32 {
        let two = self.two_names.iter().any(|t| t.contains(&n));
        if two { n - 10_000 } else { n }
    }
}

/// A value that is known.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Known {
    pub v: f64,
    /// It comes from a function such as SQRT: the control may have a little less or more (#205).
    pub rough: bool,
}

/// A value of a G65, with the variable of the macro that it sets. `None`: it is not known.
pub(crate) type Argument = (u32, Option<Known>);

/// The value of a variable (#160, #195).
#[derive(Debug, Clone, Copy)]
pub(crate) struct Value {
    v: f64,
    /// As in [`Known`].
    rough: bool,
    /// The switches that must be off for it: it was set in lines that they skip.
    under: Switches,
    /// The value with one of those switches on. `None`: it has none, or it is not followed.
    skipped: Option<f64>,
}

/// Variables that were taken away, with their values.
type Taken = Vec<(u32, Value)>;

/// The values of the variables. One that is not here has no value.
#[derive(Debug, Default)]
pub(crate) struct Variables {
    values: HashMap<u32, Value>,
    /// Which variables are local in the open O-word subroutines and macros, and those of the caller.
    callers: Vec<(RangeInclusive<u32>, Taken)>,
    /// The switch of the line that is run now.
    line: Switches,
    /// For each open call that may be skipped: its switch, and those of the calls that it is in.
    calls: Vec<Switches>,
    /// A FIX or a FUP was read of a value that is a whole number: a warning is due.
    pub on_step: Cell<bool>,
    /// A value with [`Known::rough`] was read. Whoever reads a formula clears it first.
    pub rough: Cell<bool>,
}

impl Variables {
    /// The value of `#n`, when the program may use it and has set it. One that was set in lines that
    /// a switch skips is known only in lines that the same switch skips.
    pub fn get(&self, r: &Rules, n: u32) -> Result<f64, String> {
        check(r, n)?;
        match self.values.get(&r.slot(n)) {
            Some(value) if value.under.all_in(self.under()) => {
                self.rough.set(self.rough.get() || value.rough);
                Ok(value.v)
            }
            Some(_) => Err(tr!("variables.may_be_skipped", n = n)),
            None => Err(tr!("variables.no_value", n = n)),
        }
    }

    /// The switches that are off when this line is run.
    fn under(&self) -> Switches {
        self.calls.last().map_or(self.line, |c| c.and(self.line))
    }

    /// A line starts that this switch may skip.
    pub fn line_starts(&mut self, switch: Switches) {
        self.line = switch;
    }

    /// The control may skip the line that is run now.
    pub fn line_may_be_skipped(&self) -> bool {
        self.line != Switches::NONE
    }

    /// The call of this line starts, and the control may skip it.
    pub fn skip_starts(&mut self) {
        self.calls.push(self.under());
    }

    /// That call is done.
    pub fn skip_ends(&mut self) {
        self.calls.pop();
    }

    /// With the switch on, the variable keeps the value that it had. When the two are the same, the
    /// variable is known everywhere.
    fn put(&mut self, slot: u32, Known { v, mut rough }: Known) {
        let under = self.under();
        let old = self.values.get(&slot);
        let skipped = old.and_then(|old| match old.under {
            Switches::NONE => Some(old.v),
            same if same == under => old.skipped,
            _ => None,
        });
        let same = skipped == Some(v);
        // The line may be skipped, and the old value is then the one that counts.
        rough |= same && under != Switches::NONE && old.is_some_and(|old| old.rough);
        let under = if same { Switches::NONE } else { under };
        let value = Value {
            v,
            rough,
            under,
            skipped,
        };
        self.values.insert(slot, value);
    }

    /// Sets `#n` to a value that was read just now: `rough` is that of the formula.
    pub fn set(&mut self, r: &Rules, n: u32, v: f64) {
        let rough = self.rough.take();
        self.put(r.slot(n), Known { v, rough });
    }

    /// `#n` has no value any more.
    pub fn unset(&mut self, r: &Rules, n: u32) {
        self.values.remove(&r.slot(n));
    }

    /// No variable has a value any more: the program set one, and it is not known which.
    pub fn unset_all(&mut self) {
        self.values.clear();
    }

    /// Takes the local variables away. No page, or two that disagree, say what they are now.
    pub fn take_locals(&mut self) -> Vec<(u32, Value)> {
        self.take(LOCALS)
    }

    fn take(&mut self, locals: RangeInclusive<u32>) -> Taken {
        let taken = locals.filter_map(|n| Some((n, self.values.remove(&n)?)));
        taken.collect()
    }

    /// An `o100 call` starts, with these values for #1, #2, ... One that is `None` is not known,
    /// and neither are those that the call does not give.
    pub fn enter(&mut self, args: Vec<Option<f64>>) {
        // The controls with these calls have no functions here.
        let known = |v| Known { v, rough: false };
        let args = args.into_iter().map(|v| v.map(known));
        self.enter_with(LOCALS, (1..).zip(args));
    }

    /// The same for a G65, which has its own #1 to #33 and gives each value with its variable.
    pub fn enter_macro(&mut self, args: &[Argument]) {
        self.enter_with(MACRO_LOCALS, args.iter().copied());
    }

    fn enter_with(&mut self, locals: RangeInclusive<u32>, args: impl Iterator<Item = Argument>) {
        let caller = self.take(locals.clone());
        self.callers.push((locals, caller));
        for (n, v) in args {
            if let Some(v) = v {
                self.put(n, v);
            }
        }
    }

    /// A G65 runs its macro again, and no page says if the local variables start again from the
    /// call or go on: only those that are the same in both have a value.
    pub fn same_again(&mut self, args: &[Argument]) {
        let given = |n: u32| args.iter().find(|a| a.0 == n).and_then(|a| Some(a.1?.v));
        self.values
            .retain(|n, value| !MACRO_LOCALS.contains(n) || given(*n) == Some(value.v));
    }

    /// The subroutine ends: the caller has its own local variables again.
    pub fn leave(&mut self) {
        if let Some((locals, caller)) = self.callers.pop() {
            self.take(locals);
            self.values.extend(caller);
        }
    }
}

/// `#n` is for free use on the control.
pub(crate) fn check(r: &Rules, n: u32) -> Result<(), String> {
    if r.user.iter().any(|u| u.contains(&n)) {
        return Ok(());
    }
    Err(tr!("variables.not_free", n = n))
}
