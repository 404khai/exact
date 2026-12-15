# A build reports every invalid game argument past the diagnostic limit

**Status:** Closed
**Resolution:** Surface-only refusals use the ordinary diagnostic cap in both CLI formats, after any leading data diagnostics. Regression tests compare the first reported sites.
**Systems:** Contract CLI, game surfaces
**Author:** Compiler and motion audit
**Date:** 2026-12-15
**Severity:** P3
**Related:** LLP 1245, exact2 74fbff46b

Reproduced on `bf6b653f3`.

Declare playfield(level) in .shells/surfaces.json and compile a column with 29 canvas elements, each passing a different unknown argument. The CLI returns 29 analyze-surface-arguments errors. Ordinary diagnostics stop at 20.

Apply the existing cap to both output formats when only the surface fails. Keep leading undeclared data words separate and retain the existing exceptions.
