# Web animation drops the percentage part of a translation

**Status:** Closed
**Resolution:** The default web controller emits percentage translations and combines both units with CSS math in mixed frames. The regression inspects the frames passed to animate.
**Systems:** Web motion
**Author:** Compiler and motion audit
**Date:** 2026-12-15
**Severity:** P2
**Related:** LLP 1245, exact2 d3aa795ab

Reproduced on `37b6f4dc6`.

Observe a translation from `10% 50%` to zero on a 200 by 40 element, then flush the web motion engine with its default controller. The WebAssembly samples carry both percentages. The frames sent to the element's animation all say `0px 0px`.

Carry both axes into the animation. A transition from pixels to a percentage needs both units in its intermediate frames.
