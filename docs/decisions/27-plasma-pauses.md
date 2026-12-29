## #27 - M212 and M213 with the torch on are a warning

**Decided.** On `tormach-plasma`, M212 (cut mode) or M213 (air pressure) in a cut is the warning `stop-with-torch-on`, as M1 is. Its text says that the pause depends on the Hypertherm adapter. With the torch off there is no finding.

**Why.** Our facts say that both codes pause with an M01 break when the machine has no Hypertherm adapter (Tormach UM10770 edition 1223A, p.148; `data/ncfacts/tormach-pathpilot.jsonl`, page-checked). The program does not say if the machine has one, and no page says that the torch goes out in the pause. Before, such a program passed with no message.

**Dropped.** An error: with the adapter the program is right. A note: M1 depends on the machine too (the optional stop switch, p.143) and is a warning.

**Open.** The same page gives the same pause for M211 (amps). It is still read only as a value, with no warning.

**Cost to change.** One condition in `torch_stop` (`sheet/src/read/end.rs`) and its text.
