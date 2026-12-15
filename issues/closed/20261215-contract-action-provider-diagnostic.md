# Twenty held actions hide the provider error

**Status:** Closed
**Resolution:** The root checker validates providers before collecting held-action errors. The regression test covers both sides of the diagnostic limit.
**Systems:** Contract types
**Author:** Compiler and motion audit
**Date:** 2026-12-15
**Severity:** P3
**Related:** LLP 1245, exact2 6c0c01a7b

Reproduced on `9a97cf939`.

Derive twenty root bindings from an action named bump. Provide the first binding as tap to a child that injects tap as an action. With nineteen bindings the compiler reports `type-action-provide-shape`. With twenty, the diagnostic limit fills with `type-action-held` errors before the compiler checks the provider.

Report the provider problem before the repeated errors without raising the diagnostic limit.
