# Malformed comma separators pass SVG viewBox parsing

**Status:** Open
**Systems:** SVG parser
**Author:** Compiler and motion audit
**Date:** 2026-12-15
**Severity:** P3
**Related:** LLP 1245, exact2 b70d2055c

Reproduced on `d61c680b6`.

The viewBox parser accepts `1,,2 3 4`, `,0 0 3 4` and `0 0 3 4,`. Empty fields disappear during splitting.

Allow an optional single comma between adjacent numbers with surrounding SVG whitespace. Preserve the existing treatment of zero-area boxes.
