# The vocabulary command refuses safe-area custom properties

**Status:** Closed
**Resolution:** The vocabulary parser accepts a double-dash argument if it names a documented concept. Tests cover the four edges and an unknown switch.
**Systems:** Contract CLI, vocabulary
**Author:** Compiler and motion audit
**Date:** 2026-12-15
**Severity:** P3
**Related:** LLP 1245, exact2 6c0c01a7b

Reproduced on `3cbc03d72`.

Run `contract vocab --exact-safe-area-inset-bottom`. The CLI exits with usage code 2 instead of returning the safe-area concept. The top, right and left names are also listed by the vocabulary but rejected as options.

Allow registered double-dash concept names without accepting unknown switches.
