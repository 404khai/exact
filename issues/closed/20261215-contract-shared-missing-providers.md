# A shared component omits missing providers from later paths

**Status:** Closed
**Resolution:** The expansion records the missing names at each call site and combines them in injection order. Reversing the caller order produces the same diagnostic.
**Systems:** Contract expansion, diagnostics
**Author:** Compiler and motion audit
**Date:** 2026-12-15
**Severity:** P3
**Related:** LLP 1245, exact2 fdd772320

Reproduced on `3cbc03d72`.

Use Shared below Left and Right. Both reach the same Display call in Shared. Display injects mode and heading. Left supplies only mode and Right supplies only heading.

The compiler reports only heading. Reversing the calls changes which name is lost. Collect both names once at the shared call site in declaration order. Keep distinct sites separate.
