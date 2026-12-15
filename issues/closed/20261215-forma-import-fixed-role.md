# An offered theme role cannot replace a fixed color

**Status:** Closed
**Resolution:** An accepted role replacement removes the incompatible fixed scheme marker while retaining the declaration's name, position, other metadata and comment.
**Systems:** Forma imports
**Author:** Compiler and motion audit
**Date:** 2026-12-15
**Severity:** P2
**Related:** LLP 1245, exact2 49883408f

Reproduced on `37b6f4dc6`.

Start with `AccentColor = #222222  scheme=fixed`. Import a shadcn primary of #013355 in light mode and #224466 in dark mode. Accepting the proposed role with the imported tokens fails with `forma-scheme-fixed`.

The proposed operations should be applicable as a transaction. Preserve the role's position, comment and unrelated metadata when replacing a fixed color.
