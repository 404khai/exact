# Tailwind import lets weaker selectors override root colors

**Status:** Closed
**Resolution:** The Tailwind reader ranks stylesheet declarations and backing variables with the same specificity calculation as shadcn. Tests cover light and dark aliases, ties and counts.
**Systems:** Forma, Tailwind import
**Author:** Compiler and motion audit
**Date:** 2026-12-15
**Severity:** P2
**Related:** LLP 1245, exact2 49883408f

Reproduced on `d61c680b6`.

Declare --color-ink as red in @theme, blue in :root, then green in html. Importing gives green. With an alias through --fg, a later html and .dark also win over :root and :root.dark.

Apply selector specificity on each side, breaking ties in source order. Keep the source count balanced, the existing reset and default rules, and the position of the first @theme.
