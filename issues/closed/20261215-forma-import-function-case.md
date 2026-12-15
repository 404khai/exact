# Changing the case of a CSS function loses imported tokens

**Status:** Closed
**Resolution:** The import readers recognize CSS function names case-insensitively without folding variable names. Tests cover length expressions and references.
**Systems:** Forma imports
**Author:** Compiler and motion audit
**Date:** 2026-12-15
**Severity:** P3
**Related:** LLP 1245, exact2 b54186a98

Reproduced on `37b6f4dc6`.

Import a shadcn root with `--pad: CALC(4px + 3px)` and `--gap: calc(4px + 3px)`. Only gap maps. Likewise `VAR(--tint)` fails to resolve a declared color that `var(--tint)` can read.

Recognize the function name independently of ASCII case while preserving the spelling of variable names.
