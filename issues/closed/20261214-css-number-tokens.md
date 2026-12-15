# Contract accepts incomplete decimals in CSS values

**Status:** Closed
**Resolution:** Contract, motion and the kernel now share the CSS number grammar. The lowering tests pair malformed decimals with valid values for fourteen cases, including rotate axes and percentages.
**Systems:** Contract lowering, kernel style, rotation
**Author:** Compiler and motion audit
**Date:** 2026-12-14
**Severity:** P2
**Related:** LLP 1245, exact2 d1bb122f2, e4227eaa5, be8ebff2e, bf52b7da7, 5a75ba0a5, 6e0684921

Reproduced on `e9d69077f`.

Compile a column with each of `width="1.%"`, `padding="0."`, `flex="1. 2 0px"`, `border="1.px solid red"`, `border-width="1.e1px 2px"`, `shape-margin="5.px"`, `rotate="5.deg"` and `rotate="1. 0 0 45deg"`. On text, try `columns="1.px 2"` and `column-rule="2.px solid red"`.

Each passed lowering. The readers convert the number before checking whether a digit follows the decimal point. Check the same grammar in each reader, including the velocity and axis rows. Keep valid signed numbers, leading fractions and exponents, and preserve each property's range checks.
