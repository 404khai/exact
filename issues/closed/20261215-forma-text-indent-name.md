# A valid text indent fails when its token contains hanging

**Status:** Closed
**Resolution:** The indent check distinguishes complete CSS keywords from measure names. The test exercises both keywords as token fragments and standalone words.
**Systems:** Contract lowering, Forma
**Author:** Compiler and motion audit
**Date:** 2026-12-15
**Severity:** P2
**Related:** LLP 1245, exact2 6c7a9b17f

Reproduced on `d1cac3aa6`.

Declare `indent.hanging = 12px` and set `text-indent="indent.hanging"` on text. The compiler emits `forma-kind`. Renaming the same length to indent.first works. The keyword check also finds each-line inside longer names.

Read unsupported keywords as separate words and honor declared lengths.
