# Composite style variables bypass token resolution through bindings

**Status:** Closed
**Resolution:** Style bindings resolve composite literals through state, derives and function results. The regression suite covers reassignment, missing names and preserving text outside style rows.
**Systems:** Contract lowering, Forma
**Author:** Compiler and motion audit
**Date:** 2026-12-15
**Severity:** P2
**Related:** LLP 1245, exact2 9cf233743

Reproduced on `d1cac3aa6`.

Declare ink.other and assign `"0 1px 3px var(--ink.other)"` to a state, root derive or function result. Bind it to box-shadow. All three compiled plans carry the raw variable where the inline version names ink.other. An undeclared variable also compiles without a diagnostic.

Follow the value into the style row, including reassignment, and keep ordinary text uses intact. Diagnose missing names through the same path as a direct style literal.
