//! Tools: the shape of each cutter (flat, ball, bull-nose, drill or chamfer cone) as the height of
//! its lower envelope at a distance from the axis, read from a tool table or from the tool comments
//! that CamCraft's posts write. Provenance: our own geometry and our own table format.

use std::collections::BTreeMap;

/// The shape of the cutting end.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Shape {
    Flat,
    Ball,
    /// A bull-nose end mill with this corner radius (mm).
    Bull(f64),
    /// A drill with this included point angle (degrees); plunging is its job.
    Drill(f64),
    /// A chamfer (V) cone with this included angle (degrees).
    Chamfer(f64),
}

/// One cutter, in millimetres.
#[derive(Debug, Clone, PartialEq)]
pub struct Tool {
    pub number: u32,
    pub shape: Shape,
    pub diameter: f64,
    /// Where the numbers came from (the table, or the program comment and its line).
    pub origin: String,
}

impl Tool {
    pub fn radius(&self) -> f64 {
        self.diameter / 2.0
    }

    /// Height of the lower envelope above the tip at distance `d` from the axis, or `None` beyond
    /// the radius.
    pub fn profile(&self, d: f64) -> Option<f64> {
        let r = self.radius();
        if d > r + 1e-12 {
            return None;
        }
        let d = d.min(r);
        Some(match self.shape {
            Shape::Flat => 0.0,
            Shape::Ball => r - (r * r - d * d).max(0.0).sqrt(),
            Shape::Bull(rc) => {
                let flat = r - rc;
                if d <= flat {
                    0.0
                } else {
                    let e = d - flat;
                    rc - (rc * rc - e * e).max(0.0).sqrt()
                }
            }
            Shape::Drill(a) | Shape::Chamfer(a) => d / (a.to_radians() / 2.0).tan(),
        })
    }

    pub fn is_drill(&self) -> bool {
        matches!(self.shape, Shape::Drill(_))
    }
}

fn check(t: &Tool) -> Result<(), String> {
    let bad = |what: &str| Err(format!("tool T{}: {what}", t.number));
    if !(t.diameter.is_finite() && t.diameter > 0.0) {
        return bad("the diameter must be above 0");
    }
    match t.shape {
        Shape::Bull(rc) if !(rc >= 0.0 && rc <= t.radius()) => {
            bad("the corner radius must be between 0 and the tool radius")
        }
        Shape::Drill(a) | Shape::Chamfer(a) if !(a > 0.0 && a < 180.0) => {
            bad("the included angle must be between 0 and 180 degrees")
        }
        _ => Ok(()),
    }
}

/// Reads a tool table. One tool per line: `<T> <kind> <diameter> [r=<corner>] [angle=<deg>]`,
/// kinds `flat`, `ball`, `bull`, `drill`, `chamfer`. A line `units mm` or `units inch` sets the
/// unit of the lines after it (mm by default). `#` starts a comment.
pub fn parse_table(text: &str) -> Result<BTreeMap<u32, Tool>, String> {
    let mut scale = 1.0;
    let mut out = BTreeMap::new();
    for (i, raw) in text.lines().enumerate() {
        let line = raw.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        let at = |e: String| format!("tool table line {}: {e}", i + 1);
        let f: Vec<&str> = line.split_whitespace().collect();
        if f[0].eq_ignore_ascii_case("units") {
            scale = match f.get(1).map(|s| s.to_ascii_lowercase()).as_deref() {
                Some("mm") => 1.0,
                Some("inch" | "in") => 25.4,
                _ => return Err(at("`units` takes `mm` or `inch`".into())),
            };
            continue;
        }
        if f.len() < 3 {
            return Err(at(
                "expected `<T> <kind> <diameter> [r=..] [angle=..]`".into()
            ));
        }
        let number: u32 = f[0]
            .trim_start_matches(['T', 't'])
            .parse()
            .map_err(|_| at(format!("bad tool number `{}`", f[0])))?;
        let num = |s: &str| -> Result<f64, String> {
            s.parse::<f64>()
                .map_err(|_| at(format!("bad number `{s}`")))
        };
        let diameter = num(f[2])? * scale;
        let (mut corner, mut angle) = (None, None);
        for kv in &f[3..] {
            match kv.split_once('=') {
                Some(("r", v)) => corner = Some(num(v)? * scale),
                Some(("angle", v)) => angle = Some(num(v)?),
                _ => return Err(at(format!("unknown field `{kv}`"))),
            }
        }
        let need_angle = |k: &str| angle.ok_or_else(|| at(format!("a {k} needs angle=<deg>")));
        let shape = match f[1].to_ascii_lowercase().as_str() {
            "flat" => Shape::Flat,
            "ball" => Shape::Ball,
            "bull" => Shape::Bull(corner.ok_or_else(|| at("a bull tool needs r=<corner>".into()))?),
            "drill" => Shape::Drill(need_angle("drill")?),
            "chamfer" => Shape::Chamfer(need_angle("chamfer")?),
            k => {
                return Err(at(format!(
                    "unknown kind `{k}` (flat, ball, bull, drill, chamfer)"
                )));
            }
        };
        let tool = Tool {
            number,
            shape,
            diameter,
            origin: format!("tool table line {}", i + 1),
        };
        check(&tool).map_err(at)?;
        out.insert(number, tool);
    }
    Ok(out)
}

/// Reads a tool from a CamCraft post comment such as `(T31 name - BULL-NOSE D0.25 R0.003)`, with
/// the program unit `scale` (25.4 in G20). A drill or chamfer angle is taken only from an
/// `<N>deg` in the name; without it the comment gives no tool.
pub fn from_comment(text: &str, line: usize, scale: f64) -> Option<Tool> {
    let inner = text.trim().strip_prefix('(')?.strip_suffix(')')?;
    let number: u32 = inner
        .strip_prefix('T')?
        .split_whitespace()
        .next()?
        .parse()
        .ok()?;
    let (name, spec) = inner.rsplit_once(" - ")?;
    let words: Vec<&str> = spec.split_whitespace().collect();
    let value = |p: char| {
        words
            .iter()
            .find_map(|w| w.strip_prefix(p)?.parse::<f64>().ok())
    };
    let diameter = value('D')? * scale;
    let angle = name.split_whitespace().find_map(|w| {
        w.to_ascii_lowercase()
            .strip_suffix("deg")?
            .parse::<f64>()
            .ok()
    });
    let kind = spec.to_ascii_uppercase();
    let shape = if kind.starts_with("BULL") {
        Shape::Bull(value('R')? * scale)
    } else if kind.starts_with("BALL") {
        Shape::Ball
    } else if kind.starts_with("FLAT") {
        Shape::Flat
    } else if kind.starts_with("DRILL") || kind.starts_with("SPOT") {
        Shape::Drill(angle?)
    } else if kind.starts_with("CHAMFER") {
        Shape::Chamfer(angle?)
    } else {
        return None;
    };
    let tool = Tool {
        number,
        shape,
        diameter,
        origin: format!("program comment line {line}"),
    };
    check(&tool).ok().map(|()| tool)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn table_reads_all_kinds() {
        let t = parse_table(
            "# test\nunits mm\n1 flat 6\n2 ball 6\nT3 bull 10 r=1\n4 drill 5 angle=118\nunits inch\n5 chamfer 0.25 angle=90\n",
        )
        .unwrap();
        assert_eq!(t.len(), 5);
        assert_eq!(t[&3].shape, Shape::Bull(1.0));
        assert!((t[&5].diameter - 6.35).abs() < 1e-12);
        assert!(parse_table("1 bull 6").is_err());
        assert!(parse_table("1 drill 6").is_err());
        assert!(parse_table("1 bull 6 r=4").is_err());
    }

    #[test]
    fn profiles() {
        let ball = Tool {
            number: 1,
            shape: Shape::Ball,
            diameter: 10.0,
            origin: String::new(),
        };
        assert_eq!(ball.profile(0.0), Some(0.0));
        assert!((ball.profile(5.0).unwrap() - 5.0).abs() < 1e-12);
        assert_eq!(ball.profile(5.1), None);
        let v = Tool {
            shape: Shape::Chamfer(90.0),
            ..ball.clone()
        };
        assert!((v.profile(2.0).unwrap() - 2.0).abs() < 1e-9);
        let bull = Tool {
            shape: Shape::Bull(1.0),
            ..ball
        };
        assert_eq!(bull.profile(3.9), Some(0.0));
        assert!((bull.profile(5.0).unwrap() - 1.0).abs() < 1e-12);
    }

    #[test]
    fn camcraft_comments() {
        let t = from_comment(
            "(T31 T31 LSC 1/4 3FL CR.003 - BULL-NOSE D0.25 R0.003)",
            7,
            25.4,
        )
        .unwrap();
        assert_eq!(t.number, 31);
        assert!((t.diameter - 6.35).abs() < 1e-9);
        let f = from_comment("(T205 T205 1/8 3FL flat - FLAT END MILL D0.125)", 1, 1.0).unwrap();
        assert_eq!(f.shape, Shape::Flat);
        let c = from_comment(
            "(T16 T16 3/16 90deg chamfer - CHAMFER MILL D0.1875)",
            1,
            1.0,
        )
        .unwrap();
        assert_eq!(c.shape, Shape::Chamfer(90.0));
        assert!(from_comment("(T7 T7 1/4in 118 drill - DRILL D0.25)", 1, 1.0).is_none());
        assert!(from_comment("(OPERATION: 01 Face)", 1, 1.0).is_none());
    }
}
