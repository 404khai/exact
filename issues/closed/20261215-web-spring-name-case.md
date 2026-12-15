# Capitalizing a spring function changes its settling time

**Status:** Closed
**Resolution:** Reference box measurement recognizes the spring function in any ASCII case. The duration test covers uppercase spelling.
**Systems:** Web motion
**Author:** Compiler and motion audit
**Date:** 2026-12-15
**Severity:** P3
**Related:** LLP 1245, exact2 b54186a98

Reproduced on `37b6f4dc6`.

On a 200px wide element, transition from 10% to zero with stiffness 300, damping 20 and mass 1. The parser accepts both `-exact-spring` and `-EXACT-SPRING`, but only the lowercase spelling receives the box dimensions. The durations are 1104.17 and 1095.83 ms respectively.

Use the same spelling rules throughout the web adapter.
