## #162 - Release 0.2.0, second part: what 0.1.0 can pass, said first

The first part is [162-release-0.2.0.md](162-release-0.2.0.md). Nothing was published between the two, so #166 to #176 are in 0.2.0 too.

**Decided.**

- **The part for 0.2.0 starts with "Please update: 0.1.0 can pass a program that crashes"**: the eight kinds of wrong program of #166 to #173 in plain words, before what is new. The part of a version is the text of its release, so the release says it too. The plugin's release notes say the same, with only what is true for the plugin.
- **What to do with an M code of the machine's builder.** It is an error now, also in a right program. The text says: look it up in the manual of the machine. Only if it moves nothing, does not jump or call a program, and changes nothing for what comes after it, check a copy without that code, and the result is for the copy. For any other code, or in doubt, nc2sc cannot check what comes after it, and a copy does not help: with a mirror image, the copy passes and the machine cuts the other side (`tests/builder_m_codes.rs`). The text never says that the error can be ignored.
- **An H that an Okuma block takes is not called lost.** Okuma's reader refuses each word that its block does not take, so the check for lost words (#170) does not run after it. Without this, each `G56 H1 Z45.` got the warning "nothing in this block takes it".
- **The thanks for the audit name nobody.** AGENTS.md allows no personal data here, and no consent is on record. A name can come in when the owner records that the person agrees.

**Why.** Who has 0.1.0 has to know that a pass of it can be wrong, and which programs to check again. A warning on a word that the control needs sends the reader to delete it: on Okuma, the tool length offset.

The stored programs did not show the false warning, because none of them is written for Okuma. It was found with a right program in Okuma's own form.

**Dropped.**

- *An option that lets an unknown M code pass.* A new input, and one that can pass a bad program; it needs its own issue.
- *A table of the H words of Okuma in the shared check.* The reader has it already (`check_words` in `src/okuma.rs`); two tables can differ.

**Cost to change.** The texts are in `CHANGELOG.md` and, for the plugin, in the release notes of CamCraftLabs. The Okuma rule is one condition in `src/lost_words.rs`, with a test in `tests/okuma_forms.rs`.
