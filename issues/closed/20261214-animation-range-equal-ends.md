# The compiler refuses a step at a single scroll offset

**Status:** Closed
**Resolution:** The range parser accepts equal endpoints. Tests cover equal percentages, round-trip equal named edges and place equal lengths at a single offset.
**Systems:** Kernel style, Contract lowering
**Author:** Compiler and motion audit
**Date:** 2026-12-14
**Severity:** P2
**Related:** LLP 1245, exact2 17d526f63, 38a2f77fa

Reproduced on `e9d69077f`.

On a column, `animation-range="10px 10px"` and `animation-range="50% 50%"` both fail with `lower-attr-value`. Changing the second length to `20px` compiles.

The scroll sampler already handles a collapsed interval by switching phases at its start. Preserve both authored ends through parsing, serialization and placement, including equal named edges. Keep invalid range syntax rejected.
