# Reverting a deleted token loses the comments on its values

**Status:** Closed
**Resolution:** History recovers the original trailing comments when reintroducing a token or a deleted conditional value. Round-trip tests compare the restored text.
**Systems:** Forma history
**Author:** Compiler and motion audit
**Date:** 2026-12-15
**Severity:** P2
**Related:** LLP 1245, exact2 704861dae

Reproduced on `9a97cf939`.

Declare `ink = #112233  // artwork` with a conditional value `when tone=deep: #445566  // night` and a second token. Delete ink and apply the operations from `history::revert` to the edited file.

The inverse reports no conflicts. It restores both colors but drops both comments. Restore the comments for the base and conditional declarations, including when only the conditional declaration was removed.
