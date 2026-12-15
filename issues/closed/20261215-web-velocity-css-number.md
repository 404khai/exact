# A trailing decimal point changes the velocity of a web spring

**Status:** Closed
**Resolution:** The velocity reader requires a digit after a decimal point and uses CSS whitespace. Tests compare invalid input with an omitted velocity and check a signed fractional exponent.
**Systems:** Web motion
**Author:** Compiler and motion audit
**Date:** 2026-12-15
**Severity:** P3
**Related:** LLP 1245, exact2 6e0684921

Reproduced on `37b6f4dc6`.

Run the web adapter's 20px release to zero with `translate -exact-spring(300, 20, 1)`. The velocity `5. 0` changes the second sample exactly like `5 0`. The input `5.e1 0` also changes the duration. Both spellings fail the style reader's CSS number check.

Ignore malformed velocity pairs while keeping signed fractions and exponents.
