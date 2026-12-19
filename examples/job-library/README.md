# Which program made that bracket?

A folder of old programs, turned into one page with a picture of each part: **[open the library](out/index.md)**.

[![One of the seven parts](out/bracket.png)](out/index.md)

Each row has the part, its size, the stock, the tools, the deepest cut and the number of things to look at. Select a picture for the page of that program: flat areas and their depths, holes, the tool list, and the findings with their lines.

## Run it on your own folder

**1.** Make a text file with one program on each line and the options that it needs. This is [jobs.txt](jobs.txt):

```
../lost-model/bracket.nc --control fanuc --tools ../lost-model/tools.txt
programs/slots.nc --control fanuc --stock -50,-30,0,50,30,12
```

- `--control` is the control that the program was made for.
- `--stock` is the stock in mm: `X,Y,Z` (centred, Z0 on top), or `xmin,ymin,zmin,xmax,ymax,zmax`. Leave it out and the stock is guessed from the tool paths; the index then says "guess".
- `--tools` is a tool table, for programs that do not name their tools in CamCraft's comment style.
- File names have no spaces.

**2.** Run it:

```sh
cargo run --release --example job-card -- --jobs examples/job-library/jobs.txt \
    --facts data/ncfacts --out examples/job-library/out
```

**3.** Open `index.md` in the output folder, in any viewer that shows Markdown.

## What to look at here

- **hole work** has an error: T3 is a thread mill, a shape that the converter cannot describe, so its moves are missing from the picture. The page says so.
- **island** and **LABS-TP1** have a pass that cuts nothing. See [caught-it](../caught-it/README.md).
- **first part** leaves four slivers on the corners. The picture shows them; [compare-with-model](../compare-with-model/README.md) measures them.
- A warning is not a fault. Many good programs plunge a centre-cutting end mill; the page lists it so that you can check the tool.
