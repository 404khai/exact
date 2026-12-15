# An element key error omits how to specify a list key

**Status:** Closed
**Resolution:** Invalid element key bindings explain list identity and the rebuild’s keydown handler spelling. The tests check a list key and an unrelated event as controls.
**Systems:** Contract analysis, diagnostics
**Author:** Compiler and motion audit
**Date:** 2026-12-15
**Severity:** P3
**Related:** LLP 1245, exact2 9775ed880

Reproduced on `3cbc03d72`.

Bind the numeric state index to `key=index` on a column. The first diagnostic says index is not an action. Another suggests spelling it keydown. Neither explains how to identify a repeated row.

Point authors to key on the for clause for identity and to keydown for keyboard actions. Leave unrelated handler errors alone.
