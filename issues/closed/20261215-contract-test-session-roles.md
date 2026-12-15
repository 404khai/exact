# The Contract test runner never binds its plan's color roles

**Status:** Closed
**Resolution:** The CoreEngine test harness binds a candidate's plan roles during boot and refresh and installs them on success. Its scoped binding now restores the preceding session.
**Systems:** Contract test runner, Forma
**Author:** Compiler and motion audit
**Date:** 2026-12-15
**Severity:** P2
**Related:** LLP 1245, exact2 5df3cc8d9

Reproduced on `5c463085b`.

Boot two plans with different CanvasText overrides and bind each in turn. Both resolves use the fallback. The shared test runner's bind_roles returns immediately. Eight theme tests fail, including nested boots, a refused candidate, reload and resolution without a binding.

Use the role table of the plan under test, keep it alive with the session and restore the preceding table on scope exit. Verify with the existing theme tests.
