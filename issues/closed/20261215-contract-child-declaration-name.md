# A child component refusal reveals its generated name

**Status:** Closed
**Resolution:** Host resource and task errors use the declaration part of each component identity. A conflicting import tests both refusal paths.
**Systems:** Contract type diagnostics
**Author:** Compiler and motion audit
**Date:** 2026-12-15
**Severity:** P3
**Related:** LLP 1245, exact2 6c0c01a7b

Reproduced on `bf6b653f3`.

Import Comments from ui.contract as Viewer in an app that declares another Comments. Put an exactTime resource or a timer task in the imported child. The error calls it Comments__ui, a name in neither file.

Use the component’s own declaration name at the diagnostic source and keep the root name accurate.
