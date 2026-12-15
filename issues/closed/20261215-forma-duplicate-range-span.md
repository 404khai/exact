# A duplicate parameter inherits the first line’s range error

**Status:** Closed
**Resolution:** Range probes select the first resolved parameter identity just as the design fold does. A later duplicate never inherits its range error.
**Systems:** Forma, Contract lowering
**Author:** Compiler and motion audit
**Date:** 2026-12-15
**Severity:** P3
**Related:** LLP 1245, exact2 349bcf19a

Reproduced on `d61c680b6`.

Give App.radius a range of 0..40. In params, set it to 70px and repeat it on the next line with 6px. written_ranges blames both lines for the out-of-range value, even though the second line only duplicates the name.

Probe the winning declaration once and keep the separate duplicate diagnostic.
