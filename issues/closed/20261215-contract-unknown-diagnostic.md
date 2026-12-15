# An enum error disappears when its text quotes a question mark

**Status:** Closed
**Resolution:** Diagnostic collection uses type information to identify dependent errors. Tests distinguish unknown types from literal enum text and keep independent assignment errors.
**Systems:** Contract types
**Author:** Compiler and motion audit
**Date:** 2026-12-15
**Severity:** P3
**Related:** LLP 1245, exact2 49883408f

Reproduced on `9a97cf939`.

Declare a numeric state with a string initializer and a second state with enum members on and off. In an action assign the second state a string consisting of a question mark between two backticks.

The checker reports only the initializer error. Substituting another invalid string produces both errors. Preserve independent errors even if their text resembles an unknown type, and suppress errors that actually follow from an unresolved type.
