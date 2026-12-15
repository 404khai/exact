# A weaker CSS selector wins when importing a theme

**Status:** Closed
**Resolution:** The importer ranks matching selectors per theme and scheme before resolving colors, aliases and other token kinds. Ties keep the later declaration.
**Systems:** Forma imports
**Author:** Compiler and motion audit
**Date:** 2026-12-15
**Severity:** P2
**Related:** LLP 1245, exact2 49883408f

Reproduced on `37b6f4dc6`.

Import a shadcn stylesheet with `:root { --accent: #223344; --radius: 4px; }` followed by `html { --accent: #667788; --radius: 9px; }`. The importer chooses the latter color and radius. A later `.dark` likewise beats `:root.dark`.

Resolve each target by selector specificity, using source order for ties. Apply the same winners when following references and keep the declaration counts balanced.
