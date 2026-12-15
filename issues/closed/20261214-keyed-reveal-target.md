# Keyed scrollIntoView compiles with no matching virtualized list

**Status:** Closed
**Resolution:** Lowering checks literal keyed targets and row context when the view is known. Tests cover absent targets, ordinary scroll containers, virtualized lists and unkeyed reveals.
**Systems:** Contract lowering, virtual lists
**Author:** Compiler and motion audit
**Date:** 2026-12-14
**Severity:** P2
**Related:** LLP 1245, exact2 7876f55e1

Reproduced on `e9d69077f`.

Compile a button action calling `scrollIntoView("feed", 3)` with only a `scroll id="feed"` in its view. It compiles. It also compiles if the target is missing entirely.

A keyed reveal needs a virtualized list at the addressed row depth. Refuse provably impossible literal targets at the call, preserving ordinary element reveals, runtime IDs and targets a component supplies.
