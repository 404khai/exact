# An invertible SVG matrix is lost to intermediate overflow

**Status:** Closed
**Resolution:** Affine inversion computes the determinant and translation in double precision and returns an inverse only when all six output values are finite.
**Systems:** SVG transforms
**Author:** Compiler and motion audit
**Date:** 2026-12-15
**Severity:** P2
**Related:** LLP 1245, exact2 b70d2055c

Reproduced on `d61c680b6`.

Inverting a uniform scale of 1e25 returns None even though 1e-25 fits the output type. With the matrix [1, 0, 0, 3, 2e38, 0] the translation in the inverse becomes negative infinity instead of -2e38.

Check the determinant and the final inverse using sufficient precision. Keep the singularity threshold and reject nonfinite output.
