# A variable next to a suffix silently selects a different design token

**Status:** Closed
**Resolution:** Variable substitution separates adjacent name characters. Regression cases cover both sides and verify that a joined token can no longer capture the reference.
**Systems:** Contract lowering, Forma
**Author:** Compiler and motion audit
**Date:** 2026-12-15
**Severity:** P2
**Related:** LLP 1245, exact2 6c7a9b17f

Reproduced on `d1cac3aa6`.

Declare pane.primary and pane.primary.stripe with different colors. Set a text color to `var(--pane.primary).stripe`. The compiler joins the substituted name to the suffix, producing the same plan as an explicit reference to pane.primary.stripe.

A substitution must keep the surrounding token boundaries. Reject the invalid color even when the joined name happens to exist.
