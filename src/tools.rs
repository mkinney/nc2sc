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

/// The point angles to use for a drill or a spot drill whose comments give a diameter and no
/// angle (#54). `None` assumes nothing: the tool has no shape, an error. An angle in the comment
/// or in the tool table always wins, and each tool cut with an assumed angle is a warning.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct AssumedAngles {
    pub drill: Option<f64>,
    pub spot: Option<f64>,
}

/// An included angle (degrees) as an option gives it: above 0 and below 180.
pub fn angle(what: &str, v: f64) -> Result<f64, String> {
    if v.is_finite() && v > 0.0 && v < 180.0 {
        Ok(v)
    } else {
        Err(format!(
            "{what}: the angle must be above 0 and below 180 degrees"
        ))
    }
}

/// A drill is a spot drill when its comment has the word `spot` (in any case; words are split at
/// each character that is not a letter or a digit), as in `1/4 spot drill` or `SPOT-DRILL`. Any
/// other text, `drill` or `spotface` too, is a plain drill: when it is not clear, it is a drill.
pub fn is_spot(text: &str) -> bool {
    has_word(text, "spot")
}

/// `text` has `word` in any case, with words split at each character that is not a letter or a
/// digit.
fn has_word(text: &str, word: &str) -> bool {
    text.split(|c: char| !c.is_ascii_alphanumeric())
        .any(|w| w.eq_ignore_ascii_case(word))
}

/// One cutter, in millimetres.
#[derive(Debug, Clone, PartialEq)]
pub struct Tool {
    pub number: u32,
    pub shape: Shape,
    pub diameter: f64,
    /// Where the numbers came from (the table, or the program comment and its line).
    pub origin: String,
    /// The point angle was assumed (`"drill"` or `"spot drill"`), not given (#54).
    pub assumed: Option<&'static str>,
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
            assumed: None,
        };
        check(&tool).map_err(at)?;
        out.insert(number, tool);
    }
    Ok(out)
}

/// What one tool comment says about its tool (#54).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Said {
    /// A tool read in full: its shape, its diameter (mm), and whether the comment says `spot`.
    Tool { shape: Shape, d: f64, spot: bool },
    /// A drill or spot drill with a diameter (mm) and no angle: no angle text (`deg`, `°`), and
    /// no tap or thread named. Only such a tool may take an assumed angle.
    NoAngle { d: f64, spot: bool },
    /// Anything else: a kind that is not read (a tap), no diameter, an angle that is not read or
    /// not valid, or a drill without an angle that names a tap or a thread.
    Unread,
}

/// Two diameters (mm) closer than this are the same (the rounding of the unit).
const SAME_MM: f64 = 1e-6;

impl Said {
    /// Whether two comments say the same tool: the same kind, diameter and angle.
    pub fn same(&self, o: &Said) -> bool {
        let near = |a: f64, b: f64| (a - b).abs() <= SAME_MM;
        match (*self, *o) {
            (
                Said::Tool { shape, d, spot },
                Said::Tool {
                    shape: s,
                    d: e,
                    spot: p,
                },
            ) => {
                let shapes = match (shape, s) {
                    (Shape::Bull(a), Shape::Bull(b)) => near(a, b),
                    _ => shape == s,
                };
                shapes && near(d, e) && spot == p
            }
            (Said::NoAngle { d, spot }, Said::NoAngle { d: e, spot: p }) => near(d, e) && spot == p,
            (Said::Unread, Said::Unread) => true,
            _ => false,
        }
    }

    /// The tool, with an assumed angle only for [`Said::NoAngle`].
    pub fn tool(&self, number: u32, line: usize, assume: &AssumedAngles) -> Option<Tool> {
        let (shape, diameter, assumed) = match *self {
            Said::Tool { shape, d, .. } => (shape, d, None),
            Said::NoAngle { d, spot: true } => (Shape::Drill(assume.spot?), d, Some("spot drill")),
            Said::NoAngle { d, spot: false } => (Shape::Drill(assume.drill?), d, Some("drill")),
            Said::Unread => return None,
        };
        let origin = format!("program comment line {line}");
        Some(Tool {
            number,
            shape,
            diameter,
            origin,
            assumed,
        })
    }
}

/// Reads a CamCraft post comment such as `(T31 name - BULL-NOSE D0.25 R0.003)`, with the program
/// unit `scale` (25.4 in G20): its tool number and what it says, or `None` when it is not a tool
/// comment. A drill or chamfer angle is taken only from an `<N>deg` in the name.
pub fn read_comment(text: &str, scale: f64) -> Option<(u32, Said)> {
    let inner = text.trim().strip_prefix('(')?.strip_suffix(')')?;
    let number = inner.strip_prefix('T')?.split_whitespace().next()?;
    let number: u32 = number.parse().ok()?;
    let (name, spec) = inner.rsplit_once(" - ")?;
    Some((
        number,
        said(inner, name, spec, scale).unwrap_or(Said::Unread),
    ))
}

fn said(inner: &str, name: &str, spec: &str, scale: f64) -> Option<Said> {
    let words: Vec<&str> = spec.split_whitespace().collect();
    let value = |p: char| {
        words
            .iter()
            .find_map(|w| w.strip_prefix(p)?.parse::<f64>().ok())
    };
    let d = value('D')? * scale;
    let angle = name.split_whitespace().find_map(|w| {
        w.to_ascii_lowercase()
            .strip_suffix("deg")?
            .parse::<f64>()
            .ok()
    });
    let kind = spec.to_ascii_uppercase();
    let drill = kind.starts_with("DRILL") || kind.starts_with("SPOT");
    let spot = drill && is_spot(inner);
    let shape = if kind.starts_with("BULL") {
        Shape::Bull(value('R')? * scale)
    } else if kind.starts_with("BALL") {
        Shape::Ball
    } else if kind.starts_with("FLAT") {
        Shape::Flat
    } else if drill {
        match angle {
            Some(a) => Shape::Drill(a),
            None if angle_text(name) || names_thread(name) => return None,
            None => {
                let ok = d.is_finite() && d > 0.0;
                return ok.then_some(Said::NoAngle { d, spot });
            }
        }
    } else if kind.starts_with("CHAMFER") {
        Shape::Chamfer(angle?)
    } else {
        return None;
    };
    let tool = Tool {
        number: 0,
        shape,
        diameter: d,
        origin: String::new(),
        assumed: None,
    };
    check(&tool).ok()?;
    Some(Said::Tool { shape, d, spot })
}

/// Reads one tool comment on its own (see [`read_comment`]), with `assume` for a drill that
/// gives no angle.
pub fn from_comment(text: &str, line: usize, scale: f64, assume: &AssumedAngles) -> Option<Tool> {
    let (number, said) = read_comment(text, scale)?;
    said.tool(number, line, assume)
}

/// The name mentions an angle (`deg` or `°`) that is not read as `<N>deg`.
fn angle_text(name: &str) -> bool {
    let lower = name.to_lowercase();
    lower.contains("deg") || lower.contains('°')
}

/// The name names a tap or a thread: the word `tap`, `thread`, `UNC`, `UNF` or `NPT`, or a size
/// such as `1/4-20`, `#10-32`, `M6` or `M6x1`. Such a "drill" may be a tap, and a tap drawn as a
/// drill would cut its own hole.
fn names_thread(name: &str) -> bool {
    let words = ["tap", "thread", "unc", "unf", "npt"];
    words.iter().any(|w| has_word(name, w)) || name.split_whitespace().any(thread_size)
}

fn thread_size(word: &str) -> bool {
    let w = word.trim_start_matches('#').to_ascii_lowercase();
    let number = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_digit() || c == '.');
    let metric = w
        .strip_prefix('m')
        .is_some_and(|r| match r.split_once('x') {
            Some((d, p)) => number(d) && number(p),
            None => number(r),
        });
    let inch = w.split_once('-').is_some_and(|(d, tpi)| {
        let size = !d.is_empty()
            && d.chars()
                .all(|c| c.is_ascii_digit() || c == '/' || c == '.');
        size && tpi.starts_with(|c: char| c.is_ascii_digit())
    });
    metric || inch
}

#[cfg(test)]
#[path = "tools_tests.rs"]
mod tests;
