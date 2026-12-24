"""The plugin's pictures (#22), from the designs that the plugin itself made in `plugin test --out`.

    python3 -I pictures.py --solidcraft PROGRAM --designs DIR --cases DIR --scratch DIR --out DIR

`solidcraft-cli snapshot` draws each design without the app, and rsvg-convert puts the captions on:
  <out>/cover.png                       part 4 of the examples, the part only
  <out>/images/01-program-as-part.png   the bracket of the examples, the part only
  <out>/images/02-toolpath-by-tool.png  part 4 with its toolpath, a colour for each tool
  <out>/images/03-fault-and-message.png the planted mistakes, with the import report's own words
Each is 1200 x 900. They are renders of the opened design, not pictures of SolidCraft's window, and
do not imitate it. The numbers come from the design's own properties; the message comes from the case
that `plugin test` has just compared with the plugin's report. Needs a Vulkan driver (in CI Mesa's
lavapipe), rsvg-convert and the DejaVu fonts. Provenance: our own code.
"""
import argparse
import base64
import json
import os
import subprocess
import textwrap
from xml.sax.saxutils import escape

WIDTH, HEIGHT = 1200, 900
INK, GREY, RED, BLUE = "#34465b", "#6f879c", "#b3261e", "#236ead"
KEY = "io.github.mkinney.nc2sc"


def run(command):
    done = subprocess.run(command, capture_output=True, text=True, check=False)
    if done.returncode != 0:
        raise SystemExit(f"{' '.join(command)}\n{done.stdout}\n{done.stderr}")
    return done.stdout


def read_design(solidcraft, path):
    """The design as JSON: the object with the features in textconv's text."""
    text, at, decoder = run([solidcraft, "textconv", path]), 0, json.JSONDecoder()
    while (at := text.find("{", at)) >= 0:
        try:
            value, at = decoder.raw_decode(text, at)
        except json.JSONDecodeError:
            at += 1
            continue
        if isinstance(value, dict) and "features" in value:
            return value
    raise SystemExit(f"no design in {path}")


def sketches(design):
    return [f for f in design["features"] if f.get("type") == "sketch"]


def snapshot(o, name, design, camera, height, hide):
    """A render of the design; `hide` says which sketches are suppressed in the timeline."""
    steps = [{"command": "timeline.suppress", "params": {"feature": f["id"], "suppressed": True}}
             for f in sketches(design) if hide(f)]
    script = os.path.join(o.scratch, f"{name}-steps.json")
    with open(script, "w", encoding="utf-8") as f:
        json.dump(steps, f)
    png = os.path.join(o.scratch, f"{name}-render.png")
    source = os.path.join(o.designs, f"{name}.sc")
    first = [script, "--in", source] if steps else [source]
    print(run([o.solidcraft, "snapshot", *first, "--out", png, "--width", str(WIDTH), "--height", str(height),
               "--camera", json.dumps(camera), "--no-grid", "--no-axes"]))
    return png


def text(x, y, size, colour, words, bold=False):
    weight = ' font-weight="bold"' if bold else ""
    return f'<text x="{x}" y="{y}" font-size="{size}" fill="{colour}"{weight}>{escape(words)}</text>'


def picture(o, file, png, height, captions):
    """The render at the top and the captions in the band below it."""
    with open(png, "rb") as f:
        data = base64.b64encode(f.read()).decode("ascii")
    out = os.path.join(o.out, file)
    os.makedirs(os.path.dirname(out), exist_ok=True)
    svg = os.path.join(o.scratch, os.path.basename(file) + ".svg")
    with open(svg, "w", encoding="utf-8") as f:
        f.write("\n".join([
            f'<svg xmlns="http://www.w3.org/2000/svg" width="{WIDTH}" height="{HEIGHT}" font-family="DejaVu Sans">',
            f'<rect width="{WIDTH}" height="{HEIGHT}" fill="#ffffff"/>',
            f'<image width="{WIDTH}" height="{height}" href="data:image/png;base64,{data}"/>',
            *captions, "</svg>"]))
    run(["rsvg-convert", "--unlimited", "-o", out, svg])
    print("made", file)


def facts(design):
    """The line of numbers under a picture, from the design's own properties."""
    p = design["metadata"][KEY]
    size = [b - a for a, b in zip(p["stock_mm"]["min"], p["stock_mm"]["max"])]
    stock = " x ".join(f"{v:g}" for v in (round(s, 3) for s in size))
    def count(n, word):
        return f"{n} {word}" if n == 1 else f"{n} {word}s"

    return (f"{p['program']}, read for {p['control']}: {count(len(p['operations']), 'operation')}, "
            f"stock {stock} mm, {count(p['errors'], 'error')}, {count(p['warnings'], 'warning')}")


def legend(design):
    """(colour, tool) of each tool that feeds, in the order of use, and red for the rapids."""
    p, seen = design["metadata"][KEY], []
    names = {f"T{t['number']}": t["name"] for t in p["tools"]}
    colours = {}
    for f in sketches(design):
        if " - feed" in f["name"]:
            tool = f["name"].rsplit(" ", 1)[-1].strip("()")
            if tool in names and tool not in colours:
                # The colour that SolidCraft draws the sketch in, as it saved it.
                colours[tool] = "#%02x%02x%02x" % tuple(f["sketch"]["view"]["color"])
                seen.append((colours[tool], names[tool]))
    return seen


def main():
    a = argparse.ArgumentParser()
    for name in ("--solidcraft", "--designs", "--cases", "--scratch", "--out"):
        a.add_argument(name, required=True)
    o = a.parse_args()
    os.makedirs(o.scratch, exist_ok=True)

    def every(_):
        return True

    def rapids(f):
        return " - rapid" in f["name"]

    part4 = read_design(o.solidcraft, os.path.join(o.designs, "example-part4.sc"))
    view = {"target": [0, 0, -8], "yaw": -0.55, "pitch": 0.8, "distance": 122, "fov": 0}
    png = snapshot(o, "example-part4", part4, view, 720, every)
    picture(o, "cover.png", png, 720, [
        text(50, 795, 50, INK, "Open G-code as the part it cuts", bold=True),
        text(50, 855, 30, GREY, "nc2sc for SolidCraft: .nc, .tap and .ngc milling programs")])

    bracket = read_design(o.solidcraft, os.path.join(o.designs, "example-bracket.sc"))
    view = {"target": [0, 0, -6], "yaw": -0.5, "pitch": 0.85, "distance": 148, "fov": 0}
    png = snapshot(o, "example-bracket", bracket, view, 760, every)
    picture(o, "images/01-program-as-part.png", png, 760, [
        text(50, 822, 36, INK, "The program, opened as a part", bold=True),
        text(50, 868, 17, GREY, facts(bracket) + ". The loose corners are left of the stock.")])

    view = {"target": [0, 0, -6], "yaw": -0.35, "pitch": 1.0, "distance": 122, "fov": 0}
    png = snapshot(o, "example-part4", part4, view, 660, rapids)
    rows = [text(50, 708, 32, INK, "The toolpath, a colour for each tool", bold=True)]
    for k, (colour, name) in enumerate(legend(part4)[:9]):
        x, y = 50 + 380 * (k % 3), 750 + 36 * (k // 3)
        rows.append(f'<rect x="{x}" y="{y - 15}" width="26" height="16" fill="{colour}"/>')
        rows.append(text(x + 36, y, 19, INK, name))
    rows.append(text(50, 872, 17, GREY, facts(part4) + ". Rapids are hidden here."))
    picture(o, "images/02-toolpath-by-tool.png", png, 660, rows)

    planted = read_design(o.solidcraft, os.path.join(o.designs, "example-planted-inch.sc"))
    with open(os.path.join(o.cases, "example-planted-inch.json"), encoding="utf-8") as f:
        fault = json.load(f)["expect"]["reply"]["loss_report"]["items"][0]
    view = {"target": [0, 0, -3], "yaw": -0.45, "pitch": 0.8, "distance": 95, "fov": 0}
    png = snapshot(o, "example-planted-inch", planted, view, 640, lambda f: False)
    rows = [text(50, 692, 32, INK, "What is wrong in the program is said, with its line", bold=True),
            text(50, 738, 24, RED, f"{fault['title']}: {fault['subject']}", bold=True)]
    rows += [text(50, 774 + 32 * k, 23, INK, line) for k, line in enumerate(textwrap.wrap(fault["message"], 82))]
    rows.append(text(50, 872, 17, GREY, facts(planted) + ". Red lines: rapid moves."))
    picture(o, "images/03-fault-and-message.png", png, 640, rows)


if __name__ == "__main__":
    main()
