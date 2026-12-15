# A component prop bypasses terminal cell lengths

**Status:** Closed
**Resolution:** Terminal admission checks the expanded view and unused definitions, including typed arguments. Tests cover pixel and cell lengths, unused definitions and discarded content.
**Systems:** Contract CLI, terminal
**Author:** Compiler and motion audit
**Date:** 2026-12-15
**Severity:** P2
**Related:** LLP 1245, exact2 f190b044e

Reproduced on `bf6b653f3`.

Compile a terminal entry where Box accepts a string size and sets column width to size. Passing 12px succeeds even though writing 12px directly produces terminal-length. The supported 4ch succeeds either way.

Check the values supplied by callers and preserve checks for unused definitions. Avoid checking content a component discards or repeating a refusal for the same authored site.
