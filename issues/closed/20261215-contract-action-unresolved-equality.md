# An unknown operand hides an invalid comparison with an action

**Status:** Closed
**Resolution:** The equality checker diagnoses a known action before deferring an unresolved operand. Tests cover both orders, both operators and a preceding error.
**Systems:** Contract types
**Author:** Compiler and motion audit
**Date:** 2026-12-15
**Severity:** P2
**Related:** LLP 1245, exact2 db77d20ef

Reproduced on `8599db1f2`.

In a match on none, compare the payload of the some arm to an action, as in `match none { case some(maybe) => save == maybe, case none => true }`. Both this and the reverse inequality pass the type checker. The comparison has a known action operand even if the payload type is unresolved.

Refuse both orders. An earlier unrelated diagnostic must not hide this one.
