# nc2sc @VERSION@: `gcode-sim`

See what a 3-axis milling program cuts before any metal is cut. This is the command line program. Without a download, the same converter runs in your browser: <https://labs.craftydevs.org/nc2sc/>.

**A pass is not a safety certificate.** Check every program with the control's own graphics and an air cut before you cut a part.

## Which file

| Your computer | File |
|---|---|
| Windows, 64-bit (x64) | `gcode-sim-@VERSION@-windows-x64.zip` |
| Mac with Apple silicon | `gcode-sim-@VERSION@-macos-apple-silicon.tar.gz` |
| Mac with an Intel processor | `gcode-sim-@VERSION@-macos-intel.tar.gz` |
| Linux, 64-bit (x64) | `gcode-sim-@VERSION@-linux-x64.tar.gz` |

Unpack it. It is one folder with the program, the facts about each control (`data/ncfacts`) and two examples. There is nothing to install.

## The programs are not signed

No company has signed them, so Windows and macOS warn you the first time. First compare the SHA-256 of your file with the one on the [release page](https://github.com/mkinney/nc2sc/releases/tag/v@VERSION@) (also in `SHA256SUMS` there):

- Windows, in PowerShell: `Get-FileHash gcode-sim-@VERSION@-windows-x64.zip`
- macOS: `shasum -a 256 gcode-sim-@VERSION@-macos-*.tar.gz`
- Linux: `sha256sum gcode-sim-@VERSION@-linux-x64.tar.gz`

If it is not the same, do not start the program.

- **Windows** can show "Windows protected your PC". The program starts only after you choose "Run anyway" ([Microsoft](https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/smartscreen-reputation)). Where Smart App Control is on (Windows 11), Windows can block an unsigned program: then use the web page or build it yourself.
- **macOS** says that it cannot verify the developer, or cannot check the program for malicious software, and does not start it. Close that message. Then open System Settings, Privacy & Security, scroll down and click "Open Anyway", and start the program again ([Apple](https://support.apple.com/en-us/102445)).

## Try it

Open a terminal in the unpacked folder (on Windows: PowerShell). Keep the quotes around the numbers with commas.

Windows:

```
.\gcode-sim.exe examples/caught-it/after.nc --control fanuc --tools examples/caught-it/tools.txt --stock "-50,-30,0,50,30,20" --facts data/ncfacts --out result --format brief
```

macOS and Linux:

```
./gcode-sim examples/caught-it/after.nc --control fanuc --tools examples/caught-it/tools.txt --stock "-50,-30,0,50,30,20" --facts data/ncfacts --out result --format brief
```

It ends with `verdict: PASS`, and the folder `result` has the part as STL and 3MF. The other example, `examples/planted-mistakes/planted.nc`, has mistakes on purpose: never run it on a machine.

Always give `--facts data/ncfacts`: with it, a G or M code that the control's facts do not name is reported. [All options](https://github.com/mkinney/nc2sc/blob/v@VERSION@/docs/usage.md).

These programs do not read STEP models: give the model as STL, or build with `--features step`.

## A program is judged wrongly?

Tell us, above all when a bad program passes. Read [how to report](https://github.com/mkinney/nc2sc/blob/main/docs/REPORTING.md) first: G-code from Autodesk Fusion, HSMWorks or Inventor CAM must never be attached. Then use the [problem form](https://github.com/mkinney/nc2sc/issues/new?template=nc2sc-problem.yml) and give the version (`gcode-sim --version`).
