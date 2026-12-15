# An inactive division by zero hides an out-of-range design parameter

**Status:** Closed
**Resolution:** If an isolated range probe fails, the checker uses the design’s recorded choices to recover the values selected at that line. Tests cover both directions and an in-range control.
**Systems:** Forma, Contract parameters
**Author:** Compiler and motion audit
**Date:** 2026-12-15
**Severity:** P2
**Related:** LLP 1245, exact2 c8275bbf2

Reproduced on `3cbc03d72`.

Declare a number parameter with range 0..1. Supply `calc(1 / factor)` by day and 0.2 in dim mode. Let factor be 0.25 by day and zero in dim mode. The build accepts 4 by day. Moving the formula and its nonzero denominator to the conditional line also passes.

Checking the formula outside its active mode fails and discards the result for the mode that uses it. Report the active value at the written line and preserve a valid conditional override.
