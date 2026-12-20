//! Tools from the program's own comments. A header often names the tools before G20/G21, so a
//! comment waits until the unit of the program is known. Provenance: our own code.

use nc_lint::token::Block;

use crate::interp::Interp;
use crate::issue::Units;
use crate::tools::{self, Shape, Tool};

impl Interp<'_> {
    /// Sets the program unit and reads the tool comments that waited for it.
    pub(crate) fn set_units(&mut self, u: Units) {
        self.st.units = Some(u);
        for (line, comment) in std::mem::take(&mut self.waiting) {
            self.comment_tool(line, &comment, u);
        }
    }

    /// Reads the tool comments of a block, or keeps them until the unit is known.
    pub(crate) fn read_comments(&mut self, b: &Block) {
        let mut rest = b.text.as_str();
        while let Some(open) = rest.find('(') {
            let Some(close) = rest[open..].find(')') else {
                break;
            };
            let comment = &rest[open..open + close + 1];
            match self.st.units {
                Some(u) => self.comment_tool(b.line, comment, u),
                None => self.waiting.push((b.line, comment.to_string())),
            }
            rest = &rest[open + close + 1..];
        }
    }

    /// Several comments may describe one tool (a header, then each tool change). When they agree,
    /// the first is kept; an angle that a comment gives wins over an assumed one. When they
    /// disagree on the kind, the diameter or a given angle, none is chosen: the tool gets no shape
    /// from the comments, and the run says why (#54).
    fn comment_tool(&mut self, line: usize, comment: &str, u: Units) {
        let Some(t) = tools::from_comment(comment, line, u.scale(), &self.o.assumed) else {
            // An angle that is not read is still an angle: no other comment's assumed one.
            if let Some(n) = tools::unread_angle(comment) {
                self.unread.entry(n).or_insert(line);
                if let Some(old) = self
                    .out
                    .comment_tools
                    .get(&n)
                    .filter(|t| t.assumed.is_some())
                {
                    let text = unread_text(old, line);
                    self.disagree(n, text);
                }
            }
            return;
        };
        let n = t.number;
        if self.out.comment_conflicts.contains_key(&n) {
            return;
        }
        if let Some(&l) = self.unread.get(&n).filter(|_| t.assumed.is_some()) {
            self.disagree(n, unread_text(&t, l));
            return;
        }
        let Some(old) = self.out.comment_tools.get(&n) else {
            self.out.comment_tools.insert(n, t);
            return;
        };
        match merge(old, &t) {
            Merge::Keep => {}
            Merge::Replace => {
                self.out.comment_tools.insert(n, t);
            }
            Merge::Disagree => {
                let text = format!(
                    "{} says {}, {} says {}",
                    old.origin,
                    describe(old),
                    t.origin,
                    describe(&t)
                );
                self.disagree(n, text);
            }
        }
    }

    fn disagree(&mut self, n: u32, text: String) {
        self.out.comment_tools.remove(&n);
        self.out.comment_conflicts.entry(n).or_insert(text);
    }
}

fn unread_text(assumed: &Tool, line: usize) -> String {
    format!(
        "{} says {}, program comment line {line} gives an angle in a form that is not read",
        assumed.origin,
        describe(assumed)
    )
}

#[derive(Debug, PartialEq)]
enum Merge {
    Keep,
    Replace,
    Disagree,
}

/// A diameter difference (mm) below this is the same diameter (rounding of the unit).
const SAME_MM: f64 = 1e-6;

/// How a second comment of a tool fits the first.
fn merge(old: &Tool, new: &Tool) -> Merge {
    let same_d = (old.diameter - new.diameter).abs() <= SAME_MM;
    let drills = matches!((old.shape, new.shape), (Shape::Drill(_), Shape::Drill(_)));
    match (old.assumed, new.assumed) {
        _ if !same_d => Merge::Disagree,
        (Some(_), None) if drills => Merge::Replace,
        (None, Some(_)) if drills => Merge::Keep,
        (a, b) if a == b && old.shape == new.shape => Merge::Keep,
        _ => Merge::Disagree,
    }
}

/// A tool in words, for a message: its kind, diameter and angle.
fn describe(t: &Tool) -> String {
    let d = t.diameter;
    match t.shape {
        Shape::Drill(a) => match t.assumed {
            Some(kind) => format!("a {kind} of {d:.3} mm, angle not given ({a} degrees assumed)"),
            None => format!("a drill of {d:.3} mm, {a} degrees"),
        },
        Shape::Chamfer(a) => format!("a chamfer mill of {d:.3} mm, {a} degrees"),
        Shape::Tap(x) => format!("a tap of {d:.3} mm, tap drill {x:.3} mm"),
        Shape::Flat => format!("a flat end mill of {d:.3} mm"),
        Shape::Ball => format!("a ball end mill of {d:.3} mm"),
        Shape::Bull(r) => format!("a bull-nose end mill of {d:.3} mm, corner {r:.3} mm"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tools::{AssumedAngles, from_comment};

    fn tool(c: &str) -> Tool {
        let a = AssumedAngles {
            drill: Some(118.0),
            spot: Some(90.0),
        };
        from_comment(c, 1, 1.0, &a).unwrap()
    }

    #[test]
    fn a_given_angle_wins_and_any_other_difference_disagrees() {
        let assumed = tool("(T1 drill - DRILL D5)");
        let given = tool("(T1 118deg drill - DRILL D5)");
        assert_eq!(merge(&assumed, &given), Merge::Replace);
        assert_eq!(merge(&given, &assumed), Merge::Keep);
        assert_eq!(merge(&given, &given.clone()), Merge::Keep);
        assert_eq!(merge(&assumed, &assumed.clone()), Merge::Keep);
        let other_angle = tool("(T1 135deg drill - DRILL D5)");
        assert_eq!(merge(&given, &other_angle), Merge::Disagree);
        let other_d = tool("(T1 118deg drill - DRILL D5.5)");
        assert_eq!(merge(&given, &other_d), Merge::Disagree);
        assert_eq!(
            merge(&assumed, &tool("(T1 drill - DRILL D6)")),
            Merge::Disagree
        );
        let spot = tool("(T1 spot drill - DRILL D5)");
        assert_eq!(merge(&assumed, &spot), Merge::Disagree);
        let flat = tool("(T1 flat - FLAT END MILL D5)");
        assert_eq!(merge(&assumed, &flat), Merge::Disagree);
        assert_eq!(merge(&flat, &given), Merge::Disagree);
    }
}
