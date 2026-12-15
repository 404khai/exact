# A missing callback causes a second error about an action named ?

**Status:** Closed
**Resolution:** Action expansion ignores the missing-binding placeholder after the caller has been refused. Tests keep the original prop refusal and an independent unknown call.
**Systems:** Contract syntax, diagnostics
**Author:** Compiler and motion audit
**Date:** 2026-12-15
**Severity:** P3
**Related:** LLP 1245, exact2 df348f116

Reproduced on `2c993bc2f`.

Omit a required callback prop. Let the child’s run action call callback(). The compiler reports syntax-missing-prop and adds syntax-call-target saying that ? is not an action. A number supplied in place of the callback also produces the placeholder error.

Keep the refusal at the caller. Suppress only the expansion placeholder while continuing to report real unknown action names.
