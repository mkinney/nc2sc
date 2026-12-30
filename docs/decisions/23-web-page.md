## #23 - The web page on GitHub Pages

**Changed since** by [233-release-0.3.0.md](233-release-0.3.0.md): CI opens the demo's design in SolidCraft 0.77.0.

**Decided.**
- **Where.** A static page at https://mkinney.github.io/nc2sc/, built and deployed by `.github/workflows/pages.yml`. The owner chose GitHub Pages and asked for least permissions, a strict CSP and no third-party scripts ([the comment](https://github.com/mkinney/nc2sc/issues/23#issuecomment-7872311257)). Pull requests build and test the page. Only a push to `main` deploys it, in a job that runs no code of this repository.
- **Private data.** The program is converted in the visitor's browser and is never sent anywhere. The WebAssembly module has no imports, so it cannot make a request. The policy lets the page connect only to its own site. The page stores nothing (no cookies, no local storage). A test in headless Chrome checks that every request is a GET of one of the page's own files.
- **What goes public.** The page's own files, the converter, test part 4's program (`examples/part4/part4-cut.nc`, already allowed as a demo: [part4-demo.md](part4-demo.md)) and `licences.txt`, with the licences of the crates in the module. The build fails on a crate that is neither MIT nor Apache-2.0.
- **One converter.** `convert/` (nc2sc-convert) makes the SolidCraft design. The plugin (#22) is meant to use it too, so that the page and the plugin write the same file. It started from the unfinished draft of the plugin. The design is SolidCraft's plain JSON design format, version 94, saved as `.sc`. CI opens the demo's design in SolidCraft 0.67.0 and compares the part.
- **Limits.** Programs up to 16 MiB, 1,000,000 moves (250,000 until #221), 1,000,000 grid cells and 1,600,000 mesh triangles (600,000 faces of two triangles or more until #50; the finest grid is the same). Over the moves limit the run stops with an error; over the cells or triangles limit the grid is made coarser. The report says so each time.
- **The plugin link.** It comes after the converter and its result, because a visitor comes to see a program first (the owner, 2026-12-19). It goes to the releases of mkinney/solidcraft-nc2sc until the Workshop listing exists ([the owner's comment](https://github.com/mkinney/nc2sc/issues/23#issuecomment-7872329330)). The address is one value, `PLUGIN_URL` in `web/page/config.js`.
- **No false comfort.** A run with an error never shows as good, and a run without one says that this does not prove the program safe. The control has no default on the page, because the wrong one reads a program wrongly.

**Why.** Old programs are private. A page that uploads nothing can be used for them, and a static page has no server to secure or pay for.

**Dropped.**
- Cloudflare (the issue's first text): the owner's comment replaces it. It stays possible later.
- wasm-bindgen and a 3D library: a plain C interface and about 230 lines of WebGL do the work, with no dependency to trust.
- The whole control facts in the module: they were 3 MB of its 3.5 MB. `convert/build.rs` reads them and compiles in only the codes that they name.

**Known gap.** GitHub Pages cannot send headers, so the policy is in a `<meta>` tag. There `frame-ancestors` has no effect, so another site can put the page in a frame, and the policy does not cover the worker's own script. The worker makes no request; the tests check its text and the requests that the server sees.

**Cost to change.** Moving to another host is one workflow job, and the policy could then be a header.
