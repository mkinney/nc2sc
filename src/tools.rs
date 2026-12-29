//! Tools: the shape of each cutter (flat, ball, bull-nose, drill or chamfer cone) as the height of
//! its lower envelope at a distance from the axis, read from a tool table or from the tool comments
//! that CamCraft's posts write. Thread mills come from the table only (#16); a tap also from a comment
//! that gives its thread (#59, `tap_comment.rs`).
//! Provenance: our own geometry and our own table format.

use std::collections::BTreeMap;

pub use crate::angles::{AssumedAngles, angle, is_spot};
use crate::body::Body;
use crate::catalog;
use crate::catalog::tr;
use crate::comments::quote;
use crate::limits::{MAX_TABLE_BYTES, check_size};
use crate::tap_feed::TapFeed;

/// The shape of the cutting end.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Shape {
    Flat,
    Ball,
    /// A bull-nose end mill with this corner radius (mm).
    Bull(f64),
    /// A drill with this included point angle (degrees); plunging is its job.
    Drill(f64),
    /// A chamfer (V) cone: its included angle (degrees) and the diameter of its flat tip (mm), 0 for
    /// a sharp one (#208).
    Chamfer(f64, f64),
    /// A tap with this pitch (mm); the diameter is the thread's major diameter.
    Tap(f64),
    /// A thread mill with this pitch (mm); the diameter is the cutter's own.
    ThreadMill(f64),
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
    /// The shank and the holder, when the table gives them (#17).
    pub body: Body,
    /// The radius (mm) that G41/G42 offset by when D names this tool, where the table gives a
    /// `comp=` diameter or a `wear=`; `None` is half the diameter (#1).
    pub comp: Option<f64>,
    /// What F is in a tapping cycle on Mazak in G94, for a tap (#118).
    pub tap_feed: Option<TapFeed>,
}

impl Tool {
    pub fn radius(&self) -> f64 {
        self.diameter / 2.0
    }

    /// The radius (mm) that cutter compensation offsets by for this tool's number as D.
    pub fn comp_radius(&self) -> f64 {
        self.comp.unwrap_or(self.radius())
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
            Shape::Flat | Shape::Tap(_) | Shape::ThreadMill(_) => 0.0,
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
            Shape::Drill(a) => d / (a.to_radians() / 2.0).tan(),
            Shape::Chamfer(a, tip) => (d - tip / 2.0).max(0.0) / (a.to_radians() / 2.0).tan(),
        })
    }

    /// A tool that makes a hole by going down: a drill or a tap.
    pub fn is_drill(&self) -> bool {
        matches!(self.shape, Shape::Drill(_) | Shape::Tap(_))
    }
}

fn check(t: &Tool) -> Result<(), String> {
    let bad = |what: &str| Err(tr!("tools.tool_what", tool = t.number, what = what));
    if !(t.diameter.is_finite() && t.diameter > 0.0) {
        return bad(catalog::t("tools.diameter_must_above"));
    }
    match t.shape {
        Shape::Bull(rc) if !(rc >= 0.0 && rc <= t.radius()) => {
            bad(catalog::t("tools.corner_radius_must_between"))
        }
        Shape::Drill(a) | Shape::Chamfer(a, _) if !(a > 0.0 && a < 180.0) => {
            bad(catalog::t("tools.included_angle_must_between"))
        }
        Shape::Chamfer(_, tip) if !(tip >= 0.0 && tip < t.diameter) => {
            bad(catalog::t("tools.tip_must_between"))
        }
        Shape::Tap(p) | Shape::ThreadMill(p) if !(p > 0.0 && t.core_radius() > 0.0) => {
            bad(catalog::t("tools.pitch_must_above_fit"))
        }
        _ => {
            let point = t.profile(t.radius()).unwrap_or(0.0);
            t.body.check(point).or_else(|e| bad(&e))
        }
    }
}

/// Reads a tool table. One tool per line: `<T> <kind> <diameter> [r=<corner>] [angle=<deg>]
/// [tip=<diameter>] [pitch=<pitch>|tpi=<threads per inch>] [comp=<diameter>] [wear=<radius>] [flute=<length>]
/// [shank=<diameter>] [stickout=<length> holder=<diameter>x<length>[,...]]`, kinds `flat`, `ball`,
/// `bull`, `drill`, `chamfer`, `tap`, `threadmill`; `tip` is the flat end of a `chamfer`, and the
/// last four fields are in [`Body`]. A line
/// `units mm` or `units inch` sets the unit of the lines after it (mm by default). `#` starts a
/// comment. `comp` and `wear` are for G41/G42 with this number as D (#1): `comp` is the diameter in
/// the D register (Centroid offsets by half the D diameter, CNC12 mill manual p.247), `wear` is
/// added to half the tool diameter and may be negative. One of them at most; the cut itself always
/// has the tool diameter. `f=feed` or `f=pitch` says what F is for a `tap` on Mazak in G94 ([`TapFeed`]).
/// A table over [`MAX_TABLE_BYTES`] is an error (#39), and so is a carriage return inside a line
/// (#131).
pub fn parse_table(text: &str) -> Result<BTreeMap<u32, Tool>, String> {
    check_size(catalog::t("tools.tool_table"), text.len(), MAX_TABLE_BYTES)?;
    crate::line_ends::check(catalog::t("tools.tool_table"), text)?;
    let mut scale = 1.0;
    let mut out = BTreeMap::new();
    for (i, raw) in text.lines().enumerate() {
        let line = raw.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        let at = |e: String| tr!("tools.table_line_error", line = i + 1, error = e);
        let f: Vec<&str> = line.split_whitespace().collect();
        if f[0].eq_ignore_ascii_case("units") {
            scale = match f.get(1).map(|s| s.to_ascii_lowercase()).as_deref() {
                Some("mm") => 1.0,
                Some("inch" | "in") => 25.4,
                _ => return Err(at(catalog::t("tools.units_takes_inch").into())),
            };
            continue;
        }
        if f.len() < 3 {
            return Err(at(catalog::t("tools.expected_kind_diameter_angle").into()));
        }
        let number: u32 = f[0]
            .trim_start_matches(['T', 't'])
            .parse()
            .map_err(|_| at(tr!("tools.bad_tool_number", given = quote(f[0]))))?;
        let num = |s: &str| -> Result<f64, String> {
            s.parse::<f64>()
                .map_err(|_| at(tr!("tools.bad_number", given = quote(s))))
        };
        let diameter = num(f[2])? * scale;
        let (mut corner, mut angle, mut pitch, mut comp) = (None, None, None, None::<f64>);
        let (mut body, mut tap_feed, mut tip) = (Body::default(), None, None);
        for kv in &f[3..] {
            match kv.split_once('=') {
                Some(("r", v)) => corner = Some(num(v)? * scale),
                Some(("angle", v)) => angle = Some(num(v)?),
                Some(("tip", v)) => tip = Some(num(v)? * scale),
                Some(("pitch", v)) => pitch = Some(num(v)? * scale),
                Some(("tpi", v)) => pitch = Some(25.4 / num(v)?),
                Some(("comp" | "wear", _)) if comp.is_some() => {
                    return Err(at(catalog::t("tools.give_comp_wear_once").into()));
                }
                Some(("comp", v)) => comp = Some(num(v)? * scale / 2.0),
                Some(("wear", v)) => comp = Some(diameter / 2.0 + num(v)? * scale),
                Some(("f", v)) => TapFeed::set(&mut tap_feed, v).map_err(at)?,
                Some((k, v)) if body.set(k, v, scale).map_err(at)? => {}
                _ => return Err(at(tr!("tools.unknown_field", kv = quote(kv)))),
            }
            if comp.is_some_and(|r| !(r.is_finite() && r >= 0.0)) {
                return Err(at(tr!(
                    "tools.compensation_radius_must_more",
                    kv = quote(kv)
                )));
            }
        }
        let need_angle = |k: &str| angle.ok_or_else(|| at(tr!("tools.needs_angle_deg", kind = k)));
        let need_pitch =
            |k: &str| pitch.ok_or_else(|| at(tr!("tools.needs_pitch_pitch_tpi", kind = k)));
        let shape = match f[1].to_ascii_lowercase().as_str() {
            "flat" => Shape::Flat,
            "ball" => Shape::Ball,
            "bull" => Shape::Bull(
                corner.ok_or_else(|| at(catalog::t("tools.bull_tool_needs_corner").into()))?,
            ),
            "drill" => Shape::Drill(need_angle("drill")?),
            "chamfer" => Shape::Chamfer(need_angle("chamfer")?, tip.unwrap_or(0.0)),
            "tap" => Shape::Tap(need_pitch("tap")?),
            "threadmill" => Shape::ThreadMill(need_pitch("threadmill")?),
            k => {
                return Err(at(tr!("tools.unknown_kind_flat_ball", kind = quote(k))));
            }
        };
        if tip.is_some() && !matches!(shape, Shape::Chamfer(..)) {
            return Err(at(catalog::t("tools.tip_is_for_chamfer").into()));
        }
        let tool = Tool {
            number,
            shape,
            diameter,
            origin: tr!("tools.table_line", line = i + 1),
            assumed: None,
            body,
            comp,
            tap_feed,
        };
        check(&tool).map_err(at)?;
        TapFeed::check(tap_feed, shape).map_err(at)?;
        out.insert(number, tool);
    }
    Ok(out)
}

/// What one tool comment says about its tool (#54), with its numbers as written (in mm). Two
/// comments say the same tool when they agree ([`Said::agrees`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Said {
    /// A tool read in full: its shape, its diameter (mm), and whether the comment says `spot`.
    Tool { shape: Shape, d: f64, spot: bool },
    /// A plain drill or spot drill with a diameter (mm) and no angle: the whole comment matches
    /// the grammar of [`crate::plain_drill`]. Only such a tool may take an assumed angle.
    NoAngle { d: f64, spot: bool },
    /// Anything else: a kind that is not read, a tap with no thread, no diameter, an angle that is
    /// not read or not valid, or a drill without an angle that is not a plain drill.
    Unread,
}

/// `v` to the nearest 0.000001 (mm or degree): one canonical value for the comparison of
/// comments, never for the tool itself.
pub fn round(v: f64) -> f64 {
    (v * 1e6).round() / 1e6
}

impl Said {
    /// Whether two comments say the same tool: kind, diameter and angle equal when each number is
    /// rounded once ([`round`]). The rounding is of copies made for this comparison only; the tool
    /// keeps and is checked with the numbers as written. Equal rounded copies make this
    /// transitive, so it does not depend on the order of the comments.
    pub fn agrees(&self, other: &Said) -> bool {
        self.rounded() == other.rounded()
    }

    fn rounded(&self) -> Said {
        match *self {
            Said::Tool { shape, d, spot } => {
                let shape = match shape {
                    Shape::Bull(r) => Shape::Bull(round(r)),
                    Shape::Drill(a) => Shape::Drill(round(a)),
                    Shape::Chamfer(a, tip) => Shape::Chamfer(round(a), round(tip)),
                    s => s,
                };
                let d = round(d);
                Said::Tool { shape, d, spot }
            }
            Said::NoAngle { d, spot } => Said::NoAngle { d: round(d), spot },
            Said::Unread => Said::Unread,
        }
    }

    /// The tool, with an assumed angle only for [`Said::NoAngle`]. An assumed angle that is not
    /// above 0 and below 180 gives no tool.
    pub fn tool(&self, number: u32, line: usize, assume: &AssumedAngles) -> Option<Tool> {
        let (shape, diameter, assumed) = match *self {
            Said::Tool { shape, d, .. } => (shape, d, None),
            Said::NoAngle { d, spot: true } => (Shape::Drill(assume.spot?), d, Some("spot drill")),
            Said::NoAngle { d, spot: false } => (Shape::Drill(assume.drill?), d, Some("drill")),
            Said::Unread => return None,
        };
        let origin = tr!("tools.program_comment_line", line = line);
        let tool = Tool {
            number,
            shape,
            diameter,
            origin,
            assumed,
            body: Body::default(),
            comp: None,
            tap_feed: None,
        };
        check(&tool).ok().map(|()| tool)
    }
}

/// Reads a CamCraft post comment such as `(T31 name - BULL-NOSE D0.25 R0.003)`, with the program
/// unit `scale` (25.4 in G20): its tool number and what it says, or `None` when it is not a tool
/// comment. A drill or chamfer angle is taken only from an `<N>deg` in the name.
pub fn read_comment(text: &str, scale: f64) -> Option<(u32, Said)> {
    let (number, said) = read_comment_with(text, scale, crate::plain_drill::read)?;
    let tap = || crate::tap_comment::read(number, text, scale);
    let said = Some(said).filter(|s| *s != Said::Unread).or_else(tap);
    Some((number, said.unwrap_or(Said::Unread)))
}

/// The grammar of a plain drill: tool number, name, kind and G20 to its diameter and spot.
pub(crate) type PlainDrill = fn(u32, &str, &str, bool) -> Option<(f64, bool)>;

/// [`read_comment`] with the plain drill grammar `plain_drill` (main's, for
/// [`crate::main_tapping`]).
pub(crate) fn read_comment_with(
    text: &str,
    scale: f64,
    plain_drill: PlainDrill,
) -> Option<(u32, Said)> {
    let inner = text.trim().strip_prefix('(')?.strip_suffix(')')?;
    let number = inner.strip_prefix('T')?.split_whitespace().next()?;
    let number: u32 = number.parse().ok()?;
    let (name, spec) = inner.rsplit_once(" - ")?;
    let inch = scale > 1.0;
    let plain = plain_drill(number, name.trim(), spec.trim(), inch);
    let said = match plain {
        Some((d, spot)) => Some(Said::NoAngle { d: d * scale, spot }),
        None => said(inner, name, spec, scale),
    };
    Some((number, said.unwrap_or(Said::Unread)))
}

/// A comment read in full, as before #54: a drill or chamfer needs its `<N>deg`.
fn said(inner: &str, name: &str, spec: &str, scale: f64) -> Option<Said> {
    let words: Vec<&str> = spec.split_whitespace().collect();
    let value = |p: char| {
        let v = words
            .iter()
            .find_map(|w| w.strip_prefix(p)?.parse::<f64>().ok());
        v.map(|v| v * scale)
    };
    let d = value('D')?;
    let angle = name.split_whitespace().find_map(|w| {
        w.to_ascii_lowercase()
            .strip_suffix("deg")?
            .parse::<f64>()
            .ok()
    });
    let kind = spec.to_ascii_uppercase();
    let drill = kind.starts_with("DRILL") || kind.starts_with("SPOT");
    let shape = if kind.starts_with("BULL") {
        Shape::Bull(value('R')?)
    } else if kind.starts_with("BALL") {
        Shape::Ball
    } else if kind.starts_with("FLAT") {
        Shape::Flat
    } else if drill {
        Shape::Drill(angle?)
    } else if kind.starts_with("CHAMFER") {
        Shape::Chamfer(angle?, 0.0)
    } else {
        return None;
    };
    let tool = Tool {
        number: 0,
        shape,
        diameter: d,
        origin: String::new(),
        assumed: None,
        body: Body::default(),
        comp: None,
        tap_feed: None,
    };
    check(&tool).ok()?;
    let spot = drill && is_spot(inner);
    Some(Said::Tool { shape, d, spot })
}

/// Reads one tool comment on its own (see [`read_comment`]), with `assume` for a drill that
/// gives no angle.
pub fn from_comment(text: &str, line: usize, scale: f64, assume: &AssumedAngles) -> Option<Tool> {
    let (number, said) = read_comment(text, scale)?;
    said.tool(number, line, assume)
}

#[cfg(test)]
#[path = "tools_tests.rs"]
mod tests;
