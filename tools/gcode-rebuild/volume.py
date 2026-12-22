"""Compares the volume of a SolidCraft design with the part that gcode-sim simulated.

Usage: volume.py <gcode-sim report.json> <solidcraft-cli --json-out file>
Exit 1 when they differ by more than 0.2 % of the removed material. Our own script
(CamCraftLabs#668).
"""

import json
import sys

LIMIT = 0.002


def main(report_path, measure_path):
    with open(report_path, encoding="utf-8") as f:
        report = json.load(f)
    with open(measure_path, encoding="utf-8") as f:
        volume = json.load(f)["total"]["volume_mm3"]
    low, high = report["stock_mm"]["min"], report["stock_mm"]["max"]
    stock = 1.0
    for a, b in zip(low, high):
        stock *= b - a
    simulated = report["rebuild"]["check"]["simulated_mm3"]
    removed = stock - volume
    print(f"SolidCraft removed {removed:.2f} mm3, the simulation {simulated:.2f} mm3")
    return 0 if abs(removed - simulated) <= LIMIT * simulated else 1


if __name__ == "__main__":
    sys.exit(main(*sys.argv[1:]))
