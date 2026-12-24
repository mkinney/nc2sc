## #21 - Cycle time: an estimate that names what it assumes and what it leaves out

**Decided.**

- The JSON report of the command line always gets `time`; no other field changes. It has `machine` (the rapid rates and the tool change time used, and for each if it is `assumed`), `total`, `by_tool`, `by_operation`, `longest` (at most 10 stretches with their lines), `feed_moves_without_time` and `notes`. The web page's report has the same object under `details.time`, with at most 100 tools and operations; `details.time_tools_count` and `details.operations_count` are the true counts.
- Each table has the same columns, in seconds: `cutting_s`, `air_s` (feed moves that remove nothing, by the 0.001 mm limit of the other checks), `feed_no_shape_s` (feed moves of a tool with no shape, which nobody can sort), `rapid_s`, `tool_change_s`, `dwell_s` and `total_s`.
- No machine is built in, as in [#18](18-machine-travel.md). `--rapid` and `--tool-change` (on the page: Machine times) give the numbers. Without them 10,000 mm/min and 10 s are taken. These two are round numbers of our own, from no manual, and every output says `assumed` beside them.
- A time that no fact settles is never guessed and never silent: the move or the dwell gets no time, and a note gives the count and the first line. This is so for a feed move with no F in force, F for each turn with no S or under G96, G4 on Mach3 (a setting decides between seconds and milliseconds, manual p.122) and on Mazak, and a P in a cycle whose dwell no fact names.
- Where a setting of the control can change a number, but there is one plain reading, the time is taken by that reading and a note gives the count and the first line. This is so for an F with no decimal point (Haas Setting 77, 96-8210 p.518; Mazak F91 bit 5, H740PB0041E p.40; Okuma, P200M p.29; FANUC parameter 3401 bit 0, B-64697EN/01 p.256), which counts in whole units as every other number of the run does, and for the way out of a tapped hole on Haas with no J (Setting 130) and on FANUC with a J. FANUC in mm a minute gets no note: its smallest unit is 1 mm/min (B-64694EN-2/01 p.80).
- What the engine does not move gets a note too: the way to a machine position, the pecks of G73 and G83, M0 and M1, an M6 for the tool that is in the spindle, and moves from a place that is not known. A run with errors says that the times leave out what was not simulated.
- The times change no verdict. They add no error and no warning, so no program that passed can fail by them.
- There is no advice on feeds, speeds or stepovers.

**Why.** The owner of a job wants to know where the minutes go. A total with a hidden rapid rate looks exact and is not. The feed, dwell and feed mode rules are ncfacts claims; their pages are in `src/pace.rs`.

**Dropped.**

- No time for a feed move whose F has no decimal point. The run already takes whole units for every other number, and the table of such a program would have no feed at all. The note names the risk instead.
- A table of machines, or the rapid rate of one well-known machine as the default: it is wrong for every other one, and it would look like a fact.
- A refusal without the machine times: cutting and air cutting need none of them, and they are most of the time.
- Acceleration. It needs the limits of each axis and how the control rounds corners. The note says that the machine is usually slower.
- A new warning for a feed move with no F: that is about whether the program runs, not about its time.

**Cost to change.** Another default is one constant in `src/cycle_time.rs`. A new fact about a dwell is one line in `src/pace.rs`. A renamed field of `time` breaks who reads the report. Acceleration would change the seconds of each move in one function.
