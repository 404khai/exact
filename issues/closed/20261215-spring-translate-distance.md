# Equivalent translations have different spring end times

**Status:** Closed
**Resolution:** Motion uses the box dimensions for translate spring settling. The web adapter supplies the reference box while preserving the percentage components of each sample.
**Systems:** Motion, web motion
**Author:** Compiler and motion audit
**Date:** 2026-12-15
**Severity:** P2
**Related:** LLP 1245, exact2 d3aa795ab

Reproduced on `9a97cf939`.

On a 200 by 40 box, release a translate transition to zero with stiffness 300, damping 20 and mass 1. The web motion adapter emits 266 samples for 20 points, 264 for 10% horizontally and 267 for 50% vertically. A mixed horizontal 10 points plus 5% also takes 264 samples.

When the box dimensions are available, use the physical displacement for the settling test. Preserve the mixed length and percentage components for painting and the original behavior when dimensions are unknown.
