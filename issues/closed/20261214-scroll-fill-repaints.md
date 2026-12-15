# Scrolling beyond a filled animation keeps emitting unchanged frames

**Status:** Closed
**Resolution:** The scroll sampler stores the true hold time and skips repeated samples with the same phase and active time. The motion test checks both fills and reentry.
**Systems:** Motion
**Author:** Compiler and motion audit
**Date:** 2026-12-14
**Severity:** P2
**Related:** LLP 1245, exact2 592501389, b79950f18

Reproduced on `e9d69077f`.

Bind a one-second linear opacity fade with both fills to offsets 100 through 300. Read the initial frame at zero, then move to 50. The engine emits opacity zero again. Motion beyond 300 has the same redundant work at the other end.

Keep the actual held time for a later timeline change. Emit no paint for repeated samples within an unchanged fill. Crossing a phase boundary and scrolling back into the range must still update the presentation.
