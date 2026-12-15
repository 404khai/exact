# A state initializer can call a function with the wrong list type

**Status:** Closed
**Resolution:** The type checker revisits initializers in declaration order after writes refine a slot. Tests cover direct and copied lists, handler writes and child components.
**Systems:** Contract types
**Author:** Compiler and motion audit
**Date:** 2026-12-14
**Severity:** P2
**Related:** LLP 1245, exact2 901fb3818

Reproduced on `e9d69077f`.

Check a component with `state raw = [] persist`, `state count = sum(raw)`, and an action writing `raw = ["abc"]`. Define `fn sum(items: number[]) -> number = items.length`.

The type checker accepts both this write and a numeric write. Recheck reads once the item type is known, including through another state and after handler inference. Reject the string list at the incompatible read and keep the numeric list valid.
