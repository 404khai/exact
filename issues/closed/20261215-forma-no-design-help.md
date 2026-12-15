# The missing-design error omits the available CSS import command

**Status:** Closed
**Resolution:** The no-design diagnostic names the CSS import command. The existing CLI regression now passes.
**Systems:** Contract diagnostics, Forma
**Author:** Compiler and motion audit
**Date:** 2026-12-15
**Severity:** P3
**Related:** LLP 1245, exact2 6c7a9b17f

Reproduced on `d1cac3aa6`.

Compile `color="var(--ink, #111)"` in a source with no design. The message describes app.forma but gives no import command. The existing test `a_name_the_design_lacks_is_refused_naming_the_tokens_of_its_kind` fails its check for `forma import css`.

The CLI accepts `contract forma import css <stylesheet>`. Include that recovery path when the app has no design.
