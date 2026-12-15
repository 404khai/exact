# A quoted font name hides an unrelated parameter error

**Status:** Open
**Systems:** Forma, Contract lowering
**Author:** Compiler and motion audit
**Date:** 2026-12-15
**Severity:** P2
**Related:** LLP 1245, exact2 349bcf19a

Reproduced on `d61c680b6`.

Declare type.body as a type token with value `1rem "color(--ink)"`. Set App.radius to 70px outside its range of 0..40. The written range check returns no errors. Changing only the font name to Another restores the error.

Reserve the color stand-in for a parsed profile color. Text inside a font name must not change the kind of the token.
