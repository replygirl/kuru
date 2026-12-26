# Tasks

## 1. Preserve constructed values

- [x] 1.1 Carry checked configuration claims and catalog sources through projection. Verify source order, template and catalog diagnostics with existing fixtures.
- [x] 1.2 Inspect core indices, slices and policy constructors. Document each retained internal assertion at its statement and check against the panic lint.

## 2. Verify equivalence

- [x] 2.1 Run unchanged core tests including all mode goldens and version pins without recording. Confirm no output, schema or authority change.
- [x] 2.2 Run package lint, typecheck, repository and Cospec checks. Record any deferred target checks explicitly.
