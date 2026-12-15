# Bake accepts a viewport enum that cannot hold other host answers

**Status:** Closed
**Resolution:** Bake checks the output vocabulary for declared host fact enums. Tests exercise omitted cases, all pointer states, an extra case and ordinary string fields.
**Systems:** Contract bake, viewport and page facts
**Author:** Compiler and motion audit
**Date:** 2026-12-15
**Severity:** P2
**Related:** LLP 1245, exact2 e678fff2a

Reproduced on `8a2c2ae65`.

Declare a shape for exactViewport with pointer restricted to the single member fine. Compiling and baking both succeed because the default viewport uses a fine pointer. The host can also answer coarse and none. A page visibility enum restricted to visible has the same problem.

Check finite vocabularies against the answers supported by the rebuild, including the values produced by the initial bake. Allow plain strings and enums with additional cases.
