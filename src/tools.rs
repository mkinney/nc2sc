//! Tools: the shape of each cutter (flat, ball, bull-nose, drill or chamfer cone, or a tap) as the
//! height of its lower envelope at a distance from the axis, read from a tool table or from the
//! tool comments that CamCraft's posts write. Provenance: our own geometry and our own table format.

use std::collections::BTreeMap;

use crate::threads;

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
    /// A tap whose tap drill is this diameter (mm). It cuts only the thread, which is not shown:
    /// it removes nothing, and its hole is checked instead (#54).
    Tap(f64),
}

/// The point angles to use for a drill or a spot drill whose comment gives a diameter and no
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
            Shape::Flat | Shape::Tap(_) => 0.0,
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
        Shape::Tap(d) if !(d > 0.0 && d < t.diameter) => {
            bad("the tap drill must be above 0 and below the tap's diameter")
        }
        _ => Ok(()),
    }
}

/// Reads a tool table. One tool per line: `<T> <kind> <diameter> [r=<corner>] [angle=<deg>]
/// [drill=<tap drill>]`, kinds `flat`, `ball`, `bull`, `drill`, `chamfer`, `tap`. A line `units mm` or `units inch` sets the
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
        let (mut corner, mut angle, mut drill) = (None, None, None);
        for kv in &f[3..] {
            match kv.split_once('=') {
                Some(("r", v)) => corner = Some(num(v)? * scale),
                Some(("drill", v)) => drill = Some(num(v)? * scale),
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
            "tap" => Shape::Tap(drill.ok_or_else(|| at("a tap needs drill=<tap drill>".into()))?),
            k => {
                return Err(at(format!(
                    "unknown kind `{k}` (flat, ball, bull, drill, chamfer, tap)"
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

/// Reads a tool from a CamCraft post comment such as `(T31 name - BULL-NOSE D0.25 R0.003)`, with
/// the program unit `scale` (25.4 in G20). A drill or chamfer angle is taken only from an
/// `<N>deg` in the name. Without it a chamfer gives no tool, and a drill gives one only with an
/// assumed angle (see [`is_spot`]). A tap gives one only when its name has a thread of
/// [`threads::tap_drill`].
pub fn from_comment(text: &str, line: usize, scale: f64, assume: &AssumedAngles) -> Option<Tool> {
    let (number, inner, name, spec) = parts(text)?;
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
    let mut assumed = None;
    let mut origin = format!("program comment line {line}");
    let shape = if kind.starts_with("BULL") {
        Shape::Bull(value('R')? * scale)
    } else if kind.starts_with("BALL") {
        Shape::Ball
    } else if kind.starts_with("FLAT") {
        Shape::Flat
    } else if kind.starts_with("DRILL") || kind.starts_with("SPOT") {
        match angle {
            Some(a) => Shape::Drill(a),
            // An angle in a form that is not read (`135°`, `135 deg`) is not replaced by an
            // assumed one: the tool has no shape, as before #54.
            None if unread(name) => return None,
            // A "drill" that names a tap or a thread may be a tap: a tap drawn as a drill would
            // cut its own hole. No angle is assumed for it (#54, the review of #57).
            None if has_word(name, "tap") || threads::tap_drill(name).is_some() => return None,
            None if is_spot(inner) => {
                assumed = Some("spot drill");
                Shape::Drill(assume.spot?)
            }
            None => {
                assumed = Some("drill");
                Shape::Drill(assume.drill?)
            }
        }
    } else if kind.starts_with("CHAMFER") {
        Shape::Chamfer(angle?)
    } else if kind.starts_with("TAP") {
        let (thread, drill) = threads::tap_drill(name)?;
        origin = format!("{origin}, {thread}, tap drill {drill:.3} mm (Starrett chart)");
        Shape::Tap(drill)
    } else {
        return None;
    };
    let tool = Tool {
        number,
        shape,
        diameter,
        origin,
        assumed,
    };
    check(&tool).ok().map(|()| tool)
}

/// A comment's tool number, its text inside the brackets, its name and its kind (`D...` words).
fn parts(text: &str) -> Option<(u32, &str, &str, &str)> {
    let inner = text.trim().strip_prefix('(')?.strip_suffix(')')?;
    let number = inner.strip_prefix('T')?.split_whitespace().next()?;
    let (name, spec) = inner.rsplit_once(" - ")?;
    Some((number.parse().ok()?, inner, name, spec))
}

/// The name mentions an angle (`deg` or `°`): when no `<N>deg` is read from it, the angle is
/// there in a form that is not read.
fn unread(name: &str) -> bool {
    let lower = name.to_lowercase();
    lower.contains("deg") || lower.contains('°')
}

/// The number of a drill or spot drill whose comment gives its angle in a form that is not read,
/// so that no other comment of that tool may have its angle assumed (#54).
pub fn unread_angle(text: &str) -> Option<u32> {
    let (number, _, name, spec) = parts(text)?;
    let kind = spec.to_ascii_uppercase();
    let drill = kind.starts_with("DRILL") || kind.starts_with("SPOT");
    let read = name.split_whitespace().any(|w| {
        let w = w.to_ascii_lowercase();
        w.strip_suffix("deg")
            .is_some_and(|a| a.parse::<f64>().is_ok())
    });
    (drill && unread(name) && !read).then_some(number)
}

#[cfg(test)]
#[path = "tools_tests.rs"]
mod tests;
