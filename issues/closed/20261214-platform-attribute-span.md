# Dotted platform attributes lose their suffix in diagnostics and wrap incorrectly

**Status:** Closed
**Resolution:** The parser retains the entire dotted name and the formatter wraps the assignment as a unit. The syntax tests check the duplicate span and formatting twice.
**Systems:** Contract syntax and formatter
**Author:** Compiler and motion audit
**Date:** 2026-12-14
**Severity:** P3
**Related:** LLP 1245, exact2 ade0489b1

Reproduced on `e9d69077f`.

Format `exact-map apple.mapType="satellite"` in a view. The result inserts spaces around the equals sign. Repeat the attribute and the duplicate diagnostic highlights only the five characters of `apple`.

The attribute span should cover all thirteen characters of `apple.mapType`. Format the assignment as one unit, including on continuation lines. Reformatting must leave the result unchanged.
