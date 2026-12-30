# The web page

https://labs.craftydevs.org/nc2sc/ converts a program in your browser. Nothing is uploaded.

1. Choose or drop a `.nc`, `.tap` or `.ngc` file, or press **Try it** for a real 26-operation job ([test part 4](../examples/part4/README.md)).
2. Choose the control that the program was made for. Give the stock, or leave it empty and the page guesses it from the toolpath. The drill and spot drill angles (118 and 90 degrees) are used for a plain drill that the program names without an angle ([the grammar](usage.md)), and the report lists every such tool under **Assumed point angles**; empty a field to assume nothing. **When is this used?** under the fields has the rule. Under **Tools, units and grid**, describe the tools that the program's comments do not ([the format](usage.md)).
3. Read the errors first. Then look at the part and the toolpath: feeds are blue, rapids are red.
4. Under the report, **Estimated time** shows where the program spends its time ([how](usage.md#cycle-time)). Give your machine's rapid rate and tool change time under **Machine times**; without them the page assumes some, and says so.
5. Save the part as STL (mm), or save the SolidCraft design: the part as a mesh, the toolpath as sketches and one timeline group for each operation. Open either in SolidCraft. The part has no editable features. Its mesh is closed, so SolidCraft measures its volume. In the design of a large program the part is on a coarser grid too, so that SolidCraft can open it, and points of the path that lie on a line within 0.001 mm are left out; if that is not enough, the path is thinned evenly ([why](decisions/151-design-size.md)). The report says so. The simulation and the checks always use every move. Where two pieces of material touch along an upright edge only, one corner of that edge is moved 0.001 mm, so that they do not share it. More than 8 m from zero it moves farther, because the numbers of an STL file are coarser there; a grid too fine for them is an error.

The page does what `gcode-sim` does with a program and no model, with lower limits: 16 MiB (and 64 KiB for one line, as on the command line), 1,000,000 moves (an arc is one move for each chord), 1,000,000 grid cells, less work for the cut (past it, the error `too-much-work`) and 1,600,000 triangles (above that the view and the STL show the part on a coarser grid than it was cut and checked on). It does not compare the part with a model; the command line does.

## Build and test

Needs Rust with the target `wasm32-unknown-unknown`, Python 3, and Node 22 for the tests.

```sh
sh web/build.sh                                        # makes target/web-page
node web/tests/page.mjs target/web-page                # the module and the files, no browser
node web/tests/app.mjs target/web-page                 # the page's logic with a slow worker, no browser
node web/tests/worker.mjs target/web-page              # the order of the worker's answers, no browser
node web/tests/smoke.mjs target/web-page target/smoke  # headless Chrome, with pictures
node web/tests/ends.mjs                                # Chrome and its profile go with a test, however it ends
```

The page needs a web server, also on your own computer (browsers do not load modules from a file): `python3 -m http.server -d target/web-page`.

| Folder | What |
|---|---|
| `convert/` | the conversion: cut result, toolpath, SolidCraft design, report (for the plugin, #22, too) |
| `web/src/` | its WebAssembly interface, and the vertices that the page draws |
| `web/pictures/` | the three pictures at the top, and [where they come from](../web/pictures/README.md) |
| `web/page/` | the page: plain HTML, CSS and JavaScript modules, no packages |

[Pages](../.github/workflows/pages.yml) builds and tests the page in each pull request that changes more than [text](../tools/ci/text_only.py). From `main`, labs.craftydevs.org takes the built page by itself, usually within an hour, and the old address on github.io leads there ([why](decisions/198-moved.md)). What was decided and why: [decisions/23-web-page.md](decisions/23-web-page.md).
