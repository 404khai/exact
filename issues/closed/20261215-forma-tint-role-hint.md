# An unknown tint in a design omits the supported accent role

**Status:** Closed
**Resolution:** An unresolved -exact-tint in a color expression suggests AccentColor after normal lookup. Tests cover the supported role and unrelated names.
**Systems:** Forma diagnostics
**Author:** Compiler and motion audit
**Date:** 2026-12-15
**Severity:** P3
**Related:** LLP 1245, exact2 5e609a7f3

Reproduced on `3cbc03d72`.

Set primary to -exact-tint in a Forma theme. The error lists the unknown token but omits the available AccentColor system role. The same mistake in a Contract color already suggests AccentColor.

Give the same hint for that unresolved spelling in a design. Preserve other unknown token messages and normal lookup precedence.
