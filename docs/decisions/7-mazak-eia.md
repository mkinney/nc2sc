## #7 - The Mazak EIA/ISO dialect

**Decided.**

- `--control mazak` uses the shared reader, behind a check of each block (`src/mazak.rs`, `src/mazak_words.rs`). The G and M codes are a closed list, in `docs/usage.md`; every other code is an error. The block of a refused G code is not run, and the axes that it names are not known after it. After a refused motion or cycle code, no block runs until the next motion code. A refused M code is an error, and the moves go on.
- Only EIA/ISO is read. MAZATROL programs are refused: their lines are not blocks of words, and a line of bare numbers, which the shared reader skips, is an error here.
- What a parameter sets is not guessed: a move before G90 or G91, an arc or a cycle before G17 to G19, and a length without a decimal point are errors.
- What the facts leave open is an error: Z or R in a cycle with no X or Y (p.203 says that it drills, p.204 that it only stores the data), L0 with X or Y, a hole in G91 with a Z or R kept from G90 (or the other way round), a cycle that starts below R, G28 with no axis word, two motion codes in one block, two of G28, G30 and G53, one of them with a cycle or arc code, G4 with a code that moves the tool, R, D, K or L in a G4, G28, G30, G50.1 or G53 block while a cycle is in force, and more than one P with G54.1. The P of G54.1 and the L of a cycle must be whole as written. A code with more than one decimal (G1.04, M30.00000001) is not in the list, so it is an error too; the check reads the text of the code, not its rounded number.
- X, Y, Z, I, J, K, R or L given twice in one block is an error (`word-twice`), and the block is not run. The shared reader takes the first word and loses the second with no message, so a hole or a cut could be missing. This is our choice: no fact here says which of the two the control uses.
- G41 and G42 are an error, and the path is simulated as programmed. The compensation of #1 is not used, because no one checked its rules against the facts of this control.
- A cycle block that this check holds back puts its tool in the cycle all the same, so a tool with no shape is named there too, as #63 decides for the other controls. L0 with only Z or R does not: it stores data and drills nothing (p.202).
- What the facts give but the reader cannot do is an error: `,R` and `,C`, G90 and G91 words mixed in one block (the R of a cycle counts, because it is a level in G90 and a distance in G91, p.202), the synchronous tapping codes G84.2 and G84.3, D and K in a cycle, M0 or M1 in a cycle block, G53 in G91, G87, a T word with more than 3 digits.
- R is used before I, J and K, but a full circle takes I, J and K (p.52). A helix that ends over its start, with an R, stays an error: the fact speaks only of an end that is the start.
- The arc radius check uses LinuxCNC's limits (0.5 mm, or 0.005 mm and 0.1 % of the radius). Parameter F19 sets the limit on this control, and no fact gives a number; the report's sources say so.
- G49 is a warning: with MAZATROL tool data it moves Z down by the tool length (p.128).
- `data/ncfacts/mazak-eia-iso.jsonl` and `mazak-eia-iso-640m.jsonl` are selections of unchanged lines from CamCraftLabs. The second one is there because the MATRIX facts do not name M3 to M9 and M19.

**Why.** Most of the language is the shared one, so a second reader would repeat it. The differences are in what a block may hold, and that can be checked before the block runs. On the shared path, G5.1 passes with no message, the comma of `,R5.` is skipped and the corner stays sharp, and `G91 G53 Z0.` is taken as a safe retract although it moves nothing here. The pages are in the dialect's `sources`.

**Dropped.**

- The FANUC dialect under another name: it lets the three cases above pass.
- No radius check (as for FANUC): an arc with a wrong centre would then pass with no message.
- Reading T0101 as tool 1 with offset 1: the number of digits depends on the machine (p.121).
- Taking G90 and G17 as the power-on state: a parameter decides.
- The whole fact files (1.5 MB): only the lines of the codes and rules that are used are here.

**Cost to change.** One more code is one number in `READ_G` or `READ_M`, its fact line and a test; a test compares the lists with the facts. The radius limit is one constant, to replace when a fact gives the control's own.
