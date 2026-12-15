# A label on an accent background gets a false color warning

**Status:** Closed
**Resolution:** The one-scheme check compares matching conditional foreground and background arms on the same node. Tests keep the warning when white can appear on the other fill.
**Systems:** Contract warnings, Forma
**Author:** Compiler and motion audit
**Date:** 2026-12-15
**Severity:** P3
**Related:** LLP 1245, exact2 49883408f

Reproduced on `5c463085b`.

On a text node, set the background to AccentColor when mine is true and the secondary fill otherwise. With the same condition, use white for the first arm and the platform label for the second. The compiler warns about white even though it appears only on the accent.

The existing white_on_an_accent_fill_is_not_one_scheme test fails. Match corresponding arms for this case. A different condition, an opposite arm or a nearby non-accent fill must retain its warning.
