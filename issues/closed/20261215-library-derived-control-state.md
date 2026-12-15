# A library button can show a derived state without announcing it

**Status:** Closed
**Resolution:** The library control check uses inferred derive types and follows aliases to already checked states. Tests cover silent and announced states.
**Systems:** Contract library checks, accessibility
**Author:** Compiler and motion audit
**Date:** 2026-12-15
**Severity:** P2
**Related:** LLP 1245, exact2 fdd772320

Reproduced on `3cbc03d72`.

In an exported library component with a numeric currentId prop, derive on as currentId == 2. Use on to vary a button's opacity, with a constant text label. The compiler accepts the button even though its state is silent. Passing the same state as a boolean prop triggers lower-library-control.

Check boolean and optional boolean derives with state names under LLP 1139. Avoid a second refusal when a derive merely aliases another checked state. An aria state that reads the derive should satisfy the rule.
