# The compiler offers an automatic import edit in an installed package

**Status:** Closed
**Resolution:** The loader and formatter share the same test for an app-owned target. Tests compare the guidance for an installed package and an app file.
**Systems:** Contract loader, diagnostics
**Author:** Compiler and motion audit
**Date:** 2026-12-15
**Severity:** P3
**Related:** LLP 1245, exact2 f190b044e

Reproduced on `bf6b653f3`.

Load two entries of an installed component package. Panel uses Label without importing it, and the app imports both directly. The missing-use diagnostic promises that contract fmt --uses writes the import into Panel. The formatter leaves the installed package unchanged.

Keep the proposed import text. Offer automated edits only where the formatter can apply them.
