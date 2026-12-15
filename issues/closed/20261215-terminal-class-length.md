# A named class conceals pixel lengths in terminal layouts

**Status:** Closed
**Resolution:** Terminal admission uses the compiler’s class row selection, including overrides. Tests compare cell and pixel widths, multi-value padding and an explicit override.
**Systems:** Contract terminal admission
**Author:** Compiler and motion audit
**Date:** 2026-12-15
**Severity:** P2
**Related:** LLP 1245, exact2 8f97b378f

Reproduced on `2c993bc2f`.

Give a column a width of 18px or padding of 1ch 6px. The terminal reports terminal-length. Put the same rows in style Box and set class=Box. The entry now passes without a terminal diagnostic.

Check the effective class rows, including shorthands and choices. An explicit cell width on the column should still replace the class width.
