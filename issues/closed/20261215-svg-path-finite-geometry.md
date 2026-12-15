# SVG path bounds and transforms can produce infinite coordinates

**Status:** Closed
**Resolution:** Path transforms use wider intermediates and discard invalid geometry. Bounds reject nonfinite points and spans that do not fit the output type.
**Systems:** SVG parser, vector geometry
**Author:** Compiler and motion audit
**Date:** 2026-12-15
**Severity:** P2
**Related:** LLP 1245, exact2 b70d2055c

Reproduced on `d61c680b6`.

Take the path from (-2e38, 0) to (2e38, 1). Both endpoints fit f32 but the returned bounding width is infinite. Scaling horizontally by two also produces a path containing infinite coordinates.

Keep representable results, including when large intermediate terms cancel. Reject a nonfinite input or an unrepresentable result as a whole.
