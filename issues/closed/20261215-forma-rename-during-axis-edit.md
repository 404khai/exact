# Token rename rejects a design mode removed in the same edit

**Status:** Closed
**Resolution:** Rename checks use the transaction’s final axis values, with obsolete branches excluded only from the rename comparison. The final checker still rejects dangling conditions. Tests compare edit orders, value preservation and undo.
**Systems:** Forma editor
**Author:** Compiler and motion audit
**Date:** 2026-12-15
**Severity:** P2
**Related:** LLP 1245, exact2 d0a7f571c

Reproduced on `1dd250c47`.

Start with size = small | normal | wide, ink = #111111 with a conditional when size=wide: #222222, and title = ink. The initial design checks.

In one apply_all transaction remove the wide value, rename ink to paint, then unset the wide condition on paint. The rename stops at forma-unknown-axis before the removal of the obsolete condition. Unsetting it first gives a valid design with title = paint and the same two remaining modes.

Check renames against the completed set of modes. Preserve the final error if the condition is still present. Continue to reject renames that change the evaluated values and ensure undo restores the original text.
