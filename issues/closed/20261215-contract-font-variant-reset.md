# Inheriting a font leaves two font variants behind

**Status:** Closed
**Resolution:** Both reset keywords write the numeric and ligature variant rows. The style bridge preserves the written bit on CSS clears. Tests check the plan and the control's style.
**Systems:** Contract lowering, typography
**Author:** Compiler and motion audit
**Date:** 2026-12-15
**Severity:** P2
**Related:** LLP 1245, exact2 db77d20ef

Reproduced on `8599db1f2`.

Compile a text node with `font="inherit"` or `font="unset"`. The plan clears nine font rows, omitting font-variant-numeric and font-variant-ligatures. This lets an earlier variant or the control's own starting style survive the reset.

Both longhands should carry the same written clear as the other inherited rows under LLP 1115.
