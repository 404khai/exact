# Forma rejects mixed-case easing keywords

**Status:** Closed
**Resolution:** Forma now uses the motion parser’s case-insensitive keyword lookup for both inferred and declared easing tokens. The parity test checks canonical output.
**Systems:** Forma
**Author:** Compiler and motion audit
**Date:** 2026-12-14
**Severity:** P3
**Related:** LLP 1245, exact2 a26fb0e4f

Reproduced on `e9d69077f`.

Check a theme with `easing.entry = EASE` and `easing.exit: easing = Step-End`. Both declarations report `forma-unknown-token`, although the transition parser recognizes both keywords.

Infer and evaluate the keywords with ASCII case folding. Emit canonical CSS and preserve the spelling and precedence of named references.
