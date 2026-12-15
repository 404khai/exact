# Valid terminal cell calculations are split at spaces

**Status:** Closed
**Resolution:** The terminal checker preserves balanced length expressions and uses the kernel’s calculation parser with a cell unit restriction. Tests cover nesting, percentages, shorthands and canceled pixel terms.
**Systems:** Terminal admission, kernel style
**Author:** Compiler and motion audit
**Date:** 2026-12-15
**Severity:** P2
**Related:** LLP 1245, exact2 8f97b378f

Reproduced on `2c993bc2f`.

Set a column’s width to calc(2ch + 1ch). The kernel reads the expression, but terminal admission flags the fragment calc(2ch. The same happens for min(2ch, 3ch) and padding with a calculation on one side.

Preserve the expression and check its units before simplification. A pixel term must still be refused even if it cancels.
