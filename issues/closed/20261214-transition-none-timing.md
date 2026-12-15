# A disabled transition rejects duration and easing

**Status:** Closed
**Resolution:** The parser checks duration, easing and delay for a single disabled transition. The motion tests cover property order, invalid timings and mixed lists.
**Systems:** Motion, Contract lowering
**Author:** Compiler and motion audit
**Date:** 2026-12-14
**Severity:** P2
**Related:** LLP 1245, exact2 3972febdc

Reproduced on `e9d69077f`.

Calling `Transitions::parse("none 1s")` returns `UnknownProperty("none")`. Compiling the same transition fails with `lower-attr-value`.

A single transition can name `none` in any property position and still specify duration, easing and delay. Validate its timing and produce an empty transition set. Reject multiple properties, duplicate timings and any comma list containing `none`.
