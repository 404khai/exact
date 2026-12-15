# Terminal layout accepts a pixel override and rejects a cell scale alias

**Status:** Closed
**Resolution:** Admission reads folded design values across modes and checks unresolved scale names in the terminal column. Tests cover overrides, aliases and conditional pixel values.
**Systems:** Terminal admission, Forma
**Author:** Compiler and motion audit
**Date:** 2026-12-15
**Severity:** P2
**Related:** LLP 1245, exact2 8f97b378f

Reproduced on `2c993bc2f`.

Use space.sm as column padding, and set space.sm to 13px in app.forma. A terminal build accepts the override without a terminal-length diagnostic. Conversely a length named pad that refers to an unset space.sm gets a terminal-length error.

Evaluate design and theme lengths before deciding whether a name is a terminal length. Reject a pixel alternative in any mode.
