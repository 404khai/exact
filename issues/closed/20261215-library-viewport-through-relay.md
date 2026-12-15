# An intermediate package hides a viewport read from the library checker

**Status:** Closed
**Resolution:** The provider walk crosses package wrappers while retaining the nearest provider and restricting diagnostics to library components. A two-package fixture tests both paths.
**Systems:** Contract library checks
**Author:** Compiler and motion audit
**Date:** 2026-12-15
**Severity:** P2
**Related:** LLP 1245, exact2 fdd772320

Reproduced on `3cbc03d72`.

Provide an exactViewport record in a library panel and read displayMode from the injected value in a second component of the library. Reach that component through a wrapper in a package without a design file. No lower-library-platform diagnostic appears.

Follow the component path through the wrapper. A nearer provider that supplies an ordinary record must still hide the viewport, and only library components are subject to the rule.
