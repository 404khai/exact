# A digit after a hyphen truncates the inline theme error

**Status:** Closed
**Resolution:** The theme parser explains the hyphen rule at an adjacent numeric suffix and suggests the joined identifier. Tests retain the generic error for other malformed entries.
**Systems:** Contract syntax
**Author:** Compiler and motion audit
**Date:** 2026-12-15
**Severity:** P3
**Related:** LLP 1245, exact2 6c2d9b7b4

Reproduced on `d1cac3aa6`.

Write `accent-22 = "#000"` inside an inline theme. The error says it found accent and shows an unrelated color example. The name reader stops before the minus sign.

Show the full attempted name and how to spell it as an inline identifier. Keep ordinary malformed assignments on the general diagnostic.
