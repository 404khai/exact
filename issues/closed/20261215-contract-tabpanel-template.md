# A constant role template skips the tab panel’s state boundary

**Status:** Closed
**Resolution:** Expansion recognizes a constant tab panel role through string templates and typed props. Tests compare state ownership for literal, template and dynamic roles.
**Systems:** Contract expansion, navigation
**Author:** Compiler and motion audit
**Date:** 2026-12-15
**Severity:** P2
**Related:** LLP 1245, exact2 c8275bbf2

Reproduced on `3cbc03d72`.

Pass a component the string `tabpanel` as its role below a tab navigation root. Its editor belongs to a single arm so its state begins on first selection. Write the same value as the template ``tab${"panel"}`` and the expanded tree has zero arms.

Recognize constant string templates through component arguments and type annotations. Leave data-dependent roles alone.
