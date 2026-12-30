## #22 - The SolidCraft plugin

**Decided.**

- **A crate of its own, `plugin/`, on the converter of the web page.** It adds no rule and changes none: the page and the plugin make the same design and the same findings from the same options.
- **The control has no default.** SolidCraft keeps Open off until one is chosen. A script or an agent sees no dialog, so the plugin itself also refuses an import with no control. The converter's own default (FANUC) is not used.
- **What the program leaves open is an error or is said.** No unit: mm, and an error in the report. No stock: a guess, and the report gives its corners. A tool with no shape: an error. The drill angles start at 118 and 90 degrees, as on the web page ([#54](54-drill-angles.md)), and each tool that takes one is named.
- **Every import ends with "not a safety check"**, also one with no finding, and lists what is not simulated. The findings come first.
- **Too large is refused before it is read:** 16 MiB, the converter's limit. A file that ends before its full size is refused, because a part of a program must not pass for the whole one. Over 1,000,000 moves (250,000 until #221) the part is cut short, and that is the first item of the report.
- **No permission is asked for**, and the plugin gets none: it reads the one file that the user opens and hands over one design.
- **Nothing is published by this change.** The package is an artifact of the CI run. The manifest names `mkinney/solidcraft-nc2sc` as the place of its updates ([the owner's comment](https://github.com/mkinney/nc2sc/issues/22#issuecomment-7872278777)).
- **One new dependency, `wit-bindgen`** (Bytecode Alliance; Apache-2.0 WITH LLVM-exception, Apache-2.0 or MIT), for the WebAssembly build only: it makes the Rust side of SolidCraft's plugin interface. `wasm-tools` and `solidcraft-cli` run as separate programs, each checked against a pinned SHA-256.

**Why.** The same block can cut differently on two controls ([two-controls](../../examples/two-controls/README.md)), so a silent FANUC default could show a wrong part with no finding. The other choices follow from the rule that doubtful input is an error or a clear warning.

**What it can pass.** Everything that the converter can pass: the plugin has its limits. A wrong control, stock or tool that the user gives is taken as given. A guessed stock contains the toolpath, so it can add errors for rapids beside the real stock, and it hides that a real stock is larger.

**Dropped.**

- FANUC as the default, as in the converter: see above.
- To refuse a program with errors: the user could then not see where it goes wrong.
- To hand each move to the simulation as it is read (#19): the interpreter and the simulation were two steps in the API ([38-move-cap.md](38-move-cap.md)). Since #19 the command line does it; the plugin shows the path, so it keeps its list, and the 250,000 moves stay the limit ([19-stream-moves.md](19-stream-moves.md)). Since #221 the plugin does it too ([221-long-programs.md](221-long-programs.md)).
- Pictures that imitate the app's window: the pictures here are renders of the opened design, and say so.

**Cost to change.** A default control is one line in `plugin/src/manifest.rs` and one check in `plugin/src/open.rs`. A new field goes into the converter's options and the manifest; `plugin/tests/manifest.rs` fails when they differ. A new SolidCraft interface needs a new `plugin/wit/plugin.wit` and a higher `min_host_version`.
