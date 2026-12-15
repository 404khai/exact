# The style snapshot silently drops an invalid bound color

**Status:** Closed
**Resolution:** Development snapshots record the property and the rejected value when a style binding fails. The two-session color test now observes the invalid name.
**Systems:** CoreEngine, style inspection
**Author:** Compiler and motion audit
**Date:** 2026-12-15
**Severity:** P2
**Related:** LLP 1245, exact2 5df3cc8d9

Reproduced on `eaf015fb0`.

While checking plan-local roles, bind text color to a state string with a valid theme name, then change it to a name the plan lacks. The development snapshot drops the value but records nothing. The journal check in two_plans_each_read_their_own_names gets an empty list.

Give the developer the property and rejected value. Valid colors and deliberate clears should leave the journal empty. This affects development inspection under LLP 1230.
