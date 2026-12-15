# Unsetting a parameter points to the wrong default location

**Status:** Closed
**Resolution:** Default errors resolve through the source table. For declarations in the edited design they use the parameter location in the proposed text. Tests cover installed and local components.
**Systems:** Forma server
**Author:** Compiler and motion audit
**Date:** 2026-12-15
**Severity:** P3
**Related:** LLP 1245, exact2 704861dae

Reproduced on `37b6f4dc6`.

Unset an override of 20px that exposes a 99px default outside 0..24. For an installed component the range diagnostic names `@acme/reading/index.contract` even though the source is in `node_modules/@acme/reading/index.contract`.

For a component in the design below the only override, removing the three-line params block moves the bad default from line 8 to line 5. The server still reports line 8. Use the same proposed text as the other transaction diagnostics and keep the refused file unchanged.
