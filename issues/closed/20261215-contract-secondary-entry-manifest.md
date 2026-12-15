# Main app shortcuts and intents prevent watch and terminal builds

**Status:** Closed
**Resolution:** The compiler scopes GUI shortcuts and intent faces to the main entry. Tests exercise both secondary entry points with both manifest sections and retain the main build’s refusals.
**Systems:** Contract compiler, watch and terminal entries
**Author:** Compiler and motion audit
**Date:** 2026-12-15
**Severity:** P2
**Related:** LLP 1245, exact2 6c0c01a7b

Reproduced on `bf6b653f3`.

Declare a home screen shortcut on a GUI app with separate watch and terminal entries. The two plain text entries fail with quick-actions-root. Replacing shortcuts with an intent that names a main-app tool produces intents-tool in both.

Check the GUI entry’s launch routes and tool faces only where they apply. Keep the shared app identity and validate shortcuts and intents on the main build.
