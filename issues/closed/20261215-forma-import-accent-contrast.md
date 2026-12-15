# A theme import offers a white tint behind white button labels

**Status:** Closed
**Resolution:** Role suggestions use the folded primary color and the control label threshold. Low contrast leaves the token available with a note instead of a role operation.
**Systems:** Forma imports
**Author:** Compiler and motion audit
**Date:** 2026-12-15
**Severity:** P2
**Related:** LLP 1245, exact2 49883408f

Reproduced on `37b6f4dc6`.

Import a shadcn primary of #002255 in light mode and #ffffff in dark mode. The importer offers to assign it to AccentColor. White labels on the dark side then have a 1:1 contrast ratio, below the control checker’s 3:1 threshold.

Keep the imported token available. Withhold the role operation and explain the failing scheme when the folded color would trigger the existing contrast warning.
