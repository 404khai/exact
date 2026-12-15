# A package view refuses a conditional made of valid enum cases

**Status:** Closed
**Resolution:** The package prop checker uses the compiler's contextual enum check for expressions, including list and optional values. Tests retain the refusal for invalid cases and open strings.
**Systems:** Contract lowering, package views
**Author:** Compiler and motion audit
**Date:** 2026-12-15
**Severity:** P2
**Related:** LLP 1245, exact2 6517a861e

Reproduced on `8a2c2ae65`.

Declare tone on audio-panel as enum<soft|bright>. A literal soft lowers, but `tone=(muted ? "soft" : "bright")` fails with contract-view-prop. Inference widens the choice to string and the package check only recognizes a bare literal.

Use the same expression checks as Contract props. Reject invalid alternatives and unrestricted string values. Check optional and list declarations too.
