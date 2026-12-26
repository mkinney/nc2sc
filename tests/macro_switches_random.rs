//! Random programs with `/` lines, calls in calls and L counts (#195). A small run of our own tells
//! what each one reads with the block delete switch off and on.

mod common;

use common::run;

const HEAD: &str = "O1\nG21 G90 G17\nT1 M6\nS5000 M3\nG0 X0. Y0. Z5.\n";
const M98: [&str; 4] = ["linuxcnc", "tormach", "fanuc", "haas"];

/// A line of a random program, with the variables #100 and #101.
#[derive(Clone, Copy)]
enum Do {
    Set(usize, i32),
    /// The first variable takes the second one less 1.
    Down(usize, usize),
    Use(usize),
    /// O50 or O60, and L.
    Call(usize, usize),
}

/// With a `/` or not.
type Lines = Vec<(bool, Do)>;

fn written(lines: &Lines) -> String {
    let mut out = String::new();
    for (slash, what) in lines {
        out += if *slash { "/" } else { "" };
        out += &match what {
            Do::Set(n, v) => format!("#10{n}={v}.\n"),
            Do::Down(n, m) => format!("#10{n}=[#10{m}-1.]\n"),
            Do::Use(n) => format!("G1 X#10{n} F100\n"),
            Do::Call(o, l) => format!("M98 P{o}0 L{l}\n"),
        };
    }
    out
}

/// The small run.
struct Small<'a> {
    subs: &'a [Lines; 2],
    on: bool,
    values: [Option<i32>; 2],
    /// What the lines read that no `/` skips.
    read: Vec<i32>,
}

impl Small<'_> {
    /// `None`: a variable with no value is read.
    fn run(&mut self, lines: &Lines, skipped: bool) -> Option<()> {
        for &(slash, what) in lines {
            let skipped = skipped || slash;
            if skipped && self.on {
                continue;
            }
            match what {
                Do::Set(n, v) => self.values[n] = Some(v),
                Do::Use(m) => self.read(m, skipped).map(drop)?,
                Do::Down(n, m) => self.values[n] = Some(self.read(m, skipped)? - 1),
                Do::Call(o, l) => {
                    for _ in 0..l {
                        self.run(&self.subs[o - 5], skipped)?;
                    }
                }
            }
        }
        Some(())
    }

    fn read(&mut self, n: usize, skipped: bool) -> Option<i32> {
        let v = self.values[n]?;
        if !skipped {
            self.read.push(v);
        }
        Some(v)
    }
}

/// Random numbers, the same in each run of the test (xorshift).
struct Dice(u64);

impl Dice {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n as u64) as usize
    }

    /// `first`: the first subprogram that the lines may call, 7 when they may call none.
    fn lines(&mut self, count: usize, first: usize) -> Lines {
        let mut out = Vec::new();
        for _ in 0..count {
            let what = match self.below(if first < 7 { 6 } else { 4 }) {
                0 => Do::Set(self.below(2), -1 - self.below(2) as i32),
                1 => Do::Down(self.below(2), self.below(2)),
                2 | 3 => Do::Use(self.below(2)),
                _ => Do::Call(first + self.below(7 - first), 1 + self.below(2)),
            };
            out.push((self.below(2) == 0, what));
        }
        out
    }
}

/// A program passes when, and only when, each variable that it reads has a value and no line outside
/// the `/` lines reads another one with the switch on.
#[test]
fn a_random_program_passes_only_when_it_is_right_in_both_positions() {
    let mut dice = Dice(195);
    let (mut passed, mut refused) = (0, 0);
    for i in 0..600 {
        let mut main = vec![(false, Do::Set(0, -1)), (false, Do::Set(1, -2))];
        main.extend(dice.lines(5, 5));
        let subs = [dice.lines(3, 6), dice.lines(3, 7)];
        let go = |on: bool| {
            let mut small = Small {
                subs: &subs,
                on,
                values: [None; 2],
                read: Vec::new(),
            };
            small.run(&main, false).map(|()| small.read)
        };
        let off = go(false);
        let right = off.is_some() && off == go(true);
        let (main, o50, o60) = (written(&main), written(&subs[0]), written(&subs[1]));
        let text = format!("{HEAD}{main}G0 Z5.\nM30\nO50\n{o50}M99\nO60\n{o60}M99\n");
        let control = M98[i % 4];
        let o = run(control, &text, None);
        let issues = &o.report.issues;
        assert_eq!(o.report.pass, right, "{control}: {issues:?}\n{text}");
        *(if right { &mut passed } else { &mut refused }) += 1;
    }
    assert!(passed > 100 && refused > 100, "{passed} {refused}");
}
