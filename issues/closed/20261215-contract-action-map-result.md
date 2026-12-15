# A map callback can put actions in a list

**Status:** Closed
**Resolution:** The type checker applies the list item rule to map callback results before inferring the new list type. Tests exercise mapped actions and regular values.
**Systems:** Contract types
**Author:** Compiler and motion audit
**Date:** 2026-12-15
**Severity:** P2
**Related:** LLP 1245, exact2 db77d20ef

Reproduced on `8599db1f2`.

Declare an action named save, then derive the result of `[12].map(row => save)`. The type checker accepts the expression. Writing the list as `[save]` is refused. An action cannot be stored as a list item under LLP 1006.

Check the returned expression before constructing the list type, including when an expression immediately reads its length. Keep ordinary mapped values valid.
