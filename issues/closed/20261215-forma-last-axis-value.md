# Removing the last design mode blames valid syntax and hides its uses

**Status:** Closed
**Resolution:** Before writing an empty axis, the editor explains that one value must remain and reports each dependent token or parameter condition at its source line. Tests cover used and unused modes and a valid replacement.
**Systems:** Forma editor
**Author:** Compiler and motion audit
**Date:** 2026-12-15
**Severity:** P3
**Related:** LLP 1245, exact2 704861dae

Reproduced on `2c993bc2f`.

Declare size = small as the sole value of its axis. Use when size=small on a token or a component parameter. The design checks. Run remove-axis-value for size and small. It reports forma-syntax on the valid declaration, claiming that an identifier is required. No diagnostic points to the dependent condition.

Explain that an axis needs at least one value and identify the conditions that still refer to this one. Do not suggest an unavailable whole-axis operation. Leave edits that remove one of several values subject to the normal transaction check.
