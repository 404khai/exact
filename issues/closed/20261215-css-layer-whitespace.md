# A bound z-index accepts non-CSS whitespace

**Status:** Closed
**Resolution:** The z-index value and unset readers trim the same five CSS whitespace characters. Tests exercise the integer, auto and unset paths.
**Systems:** Kernel style
**Author:** Compiler and motion audit
**Date:** 2026-12-15
**Severity:** P3
**Related:** LLP 1245, exact2 43cdc49a5

Reproduced on `d61c680b6`.

Pass 10 followed by U+0085 to the integer reader for z-index. It returns 10. U+00A0 before auto and after unset also passes the keyword checks. These characters are part of the token.

Trim only CSS whitespace on this row. Keep ordinary spaces, tabs, newlines, form feeds and carriage returns valid.
