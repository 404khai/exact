# Native module diagnostics suggest calls that are out of scope

**Status:** Closed
**Resolution:** Repair examples resolve the module name through the calling file’s imports. Tests cover source, send and no-answer calls through aliases.
**Systems:** Contract module diagnostics
**Author:** Compiler and motion audit
**Date:** 2026-12-15
**Severity:** P3
**Related:** LLP 1245, exact2 6c0c01a7b

Reproduced on `bf6b653f3`.

Import ring as chime and bellStatus as checkBell from the bell fixture. Read chime as a resource or assign its empty answer to a mutation. The suggested code calls ring. Sending checkBell as a mutation suggests bellStatus.

Show a valid name from the file that contains the call. Cover both statement and expression repairs and keep the interface name for identifying the declaration.
