# A reusable resource gets a different repair for every caller

**Status:** Closed
**Resolution:** The launch warning checks expanded values, then uses the original resource arguments for its location and repair. A repeated component gets one usable suggestion.
**Systems:** Contract resource warnings
**Author:** Compiler and motion audit
**Date:** 2026-12-15
**Severity:** P3
**Related:** LLP 1245, exact2 74fbff46b

Reproduced on `bf6b653f3`.

Pass the root clock and an item number to two Row instances. Each Row declares fetchPage(item, time.epochAtZero). The two launch-identity warnings recommend fetchPage(3) and fetchPage(4), both referring to clock outside Row’s scope.

Use the expanded arguments to detect the changing identity and the authored declaration to describe the fix. Emit one warning at the authored argument for the two calls.
