# An empty font family loses its authored declaration during inspection

**Status:** Closed
**Resolution:** Inspection distinguishes a cleared family from a stack index. Tests cover literal, prop and conditional clears and check that no error was recorded.
**Systems:** CoreEngine, style inspection
**Author:** Compiler and motion audit
**Date:** 2026-12-15
**Severity:** P2
**Related:** LLP 1245, exact2 769569e5c

Reproduced on `eaf015fb0`.

Bind font-family to an empty string as a literal, through a prop and in a conditional. The style snapshot treats it as an invalid stack index, losing the written bit. The existing an_empty_font_family_keeps_its_written_bit test fails at the literal.

Under LLP 1115, an authored clear still counts as a declaration. Clear the value without dropping that bit or warning about the intentional clear.
