# One missing color inside light-dark produces two errors

**Status:** Closed
**Resolution:** The lowerer records failed synthetic expressions and skips the redundant style error at that literal. A regression checks separate rows with the same missing color.
**Systems:** Contract lowering, Forma
**Author:** Compiler and motion audit
**Date:** 2026-12-15
**Severity:** P3
**Related:** LLP 1245, exact2 6c7a9b17f

Reproduced on `d1cac3aa6`.

Define ink.other and compile `color="light-dark(ink.other, ink.missing)"`. The complete error list names ink.missing twice at the same literal, once while folding the color and once while checking its style row.

Keep the specific fold diagnostic once. Independent rows still need separate errors.
