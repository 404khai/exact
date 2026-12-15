# A quoted package filename exposes the internal Forma parameter name

**Status:** Closed
**Resolution:** The Forma server rewrites names in JSON strings and keys before serialization. A quoted package filename now resolves to the same public identity throughout the reply.
**Systems:** Forma server, package parameters
**Author:** Compiler and motion audit
**Date:** 2026-12-15
**Severity:** P3
**Related:** LLP 1245, exact2 704861dae

Reproduced on `9a97cf939`.

On a system that allows a double quote in a filename, export `qu"oted.contract` as a package entry and resolve Card.inset with the Forma server.

The reply carries an internal name such as `param.fcd8f199d.Card.inset` in the token field. The nested names use the public package path. A file with no quote resolves consistently. Use the public identity throughout the reply, including JSON keys.
