# Missing measure tokens produce generic property errors

**Status:** Closed
**Resolution:** The style checker identifies absent dotted measures in otherwise valid values, including shorthand sides and conditional arms. Regression tests keep syntax and wrong-kind diagnostics distinct.
**Systems:** Contract lowering, Forma
**Author:** Compiler and motion audit
**Date:** 2026-12-15
**Severity:** P3
**Related:** LLP 1245, exact2 d0c620cd1

Reproduced on `37b6f4dc6`.

In an app that defines `space.row = 4px`, build a column with `padding="0 space.missing"`. The compiler reports `lower-attr-value` and quotes only the second side. The same generic error appears in width, CSS math, grid tracks, flex and conditional values. Substituting space.row builds successfully.

For missing dotted design names, identify the token and the authored value with `forma-unknown-token`. Keep the original diagnostic for malformed CSS or a known token of the wrong kind.
