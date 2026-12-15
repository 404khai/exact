# Generated fetch types allow upload progress without a stream

**Status:** Open
**Systems:** Contract TypeScript declarations
**Author:** Compiler and motion audit
**Date:** 2026-12-14
**Severity:** P2
**Related:** LLP 1245, exact2 02f933da2

Reproduced on `e9d69077f`.

Generate the declarations for a Contract app and load them alongside the DOM library in strict TypeScript. The call `fetch(url, { method: "PUT", exactUploadProgress: true })` type-checks. The upload has no callback to receive progress or its final response.

Require `exactStream` when progress may be enabled. Preserve ordinary fetch, explicit false and the callback's inferred return type.
