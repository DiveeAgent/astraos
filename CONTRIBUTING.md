# Taking part in astraOS

**Reporting a fault.** Say which version you have (Settings → General → About), which computer, what you did and what happened. A picture helps. Faults that endanger people's data belong in a [private report](https://github.com/tnuproject/astraos/security/advisories/new), not in an issue.

**Translating.** The words of the system are in `assets/lang/*.txt`, those of MyAstra in `phone/lang/*.txt`: one line for each, `English = Translation`. `python3 tools/words.py it` shows what Italian still lacks.

**Writing code.**

- Open an issue first if it is more than a small repair, so that nobody works in vain.
- `cargo test --workspace` has to pass (on macOS with `--exclude astrad`).
- Lines are long here: turn on line wrapping. Please keep to the style of the file you are in and do not reformat it.
- What people read on the screen is short, plain and the same word for the same thing. It needs a translation in all five languages.
- Movement comes from `crates/sysanim`, colours from `crates/ui/src/theme.rs`. Neither is written by hand in an app.
- No pictures, fonts, sounds or code from other systems unless their licence allows it. Name the source.

By sending a change you agree that it is published under the licence of this project, GPL-3.0-or-later.
