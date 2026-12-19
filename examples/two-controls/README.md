# One arc, two controls

[arc.nc](arc.nc) has an arc that does not quite close. It starts 8.000 mm from its centre and ends 8.012 mm from it. Such arcs come from rounded numbers or from an edit by hand.

![The part, the same on both](out/arc.png)

Line 18:

```
G3 X0. Y8.012 I-8. J0.
```

| Control | Result | Why |
|---|---|---|
| FANUC | no finding | The limit is a setting of the machine: parameter 3410. Above it, the control stops with alarm PS0020 (FANUC America D74F-0210-PB11/02.1, p. 110) |
| LinuxCNC | **refused**, line 18 | An error above 0.5 mm, or above both 0.005 mm and 0.1 % of the radius (LinuxCNC Documentation 2.9.7, PDF p. 934). Here: 0.012 mm, and 0.1 % is 0.008 mm |

So "no finding" on FANUC means that the program does not decide it: **look at parameter 3410 of your machine**. If its value is under 0.012 mm, the FANUC refuses the arc too.

The limits come from [ncfacts](../../data/ncfacts/README.md), our table of facts from the control manuals, each with its page. PathPilot is stricter still: 0.002 mm (Tormach UM10564 24R manual, p. 173).

## Run it

```sh
cargo run --release --example job-card -- examples/two-controls/arc.nc --control fanuc \
    --also linuxcnc --tools examples/two-controls/tools.txt --stock 60,40,10 --out arc-out
```

[The page](out/arc.md) has the section "Only on linuxcnc".
