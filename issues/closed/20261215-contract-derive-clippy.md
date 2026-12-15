# Clippy rejects the direct derive alias loop

**Status:** Closed
**Resolution:** The alias resolver checks its mode once before following identifier expressions. Clippy and the derive tests cover the change.
**Systems:** Contract syntax
**Author:** Compiler and motion audit
**Date:** 2026-12-15
**Severity:** P3
**Related:** LLP 1245, exact2 517756b13

Reproduced on `5c463085b`.

Run `cargo clippy -p contract-syntax --lib --no-deps`. The direct alias walk tests an immutable resolution flag on each iteration. Clippy stops with `while_immutable_condition` in `inline/derives.rs`.

Guard the walk once. Keep iterating over alias expressions without adding stack frames or changing the expansion limit.
