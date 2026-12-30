# The pictures at the top of the web page

All three show the page's example job, [test part 4](../../examples/part4/README.md), and are real output. `web/build.sh` copies them beside the page. They are Apache-2.0, as this repository.

| File | What | Where it comes from |
|---|---|---|
| `program.svg` | eight lines of the program | lines 13 to 20 of `examples/part4/part4-cut.nc`, unchanged; `web/tests/page.mjs` checks it |
| `part.webp` | the part that it cuts, with the feed moves in blue | the page's own 3D view, by `make.mjs` in headless Chrome; the rapids are hidden |
| `design.webp` | the design, opened by SolidCraft | cut from `plugin/docs/cover.png` by `make.mjs`, with the background made clear. That is a render by `solidcraft-cli snapshot` of the design that the plugin made ([plugin/ci/pictures.py](../../plugin/ci/pictures.py)), with the toolpath sketches hidden. It is not a picture of SolidCraft's window |

Make the two `.webp` files again when the 3D view or the render changes:

```sh
sh web/build.sh
node web/pictures/make.mjs target/web-page   # and the path of Chrome, if it is not google-chrome
```
