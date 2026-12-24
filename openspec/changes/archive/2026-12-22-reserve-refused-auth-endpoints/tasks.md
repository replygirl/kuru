# Tasks

## 1. Isolate loopback endpoints

- [x] 1.1 Reproduce the competing bind in the proved-unsent caller loss test, then remove the bind gap there and verify a competing bind fails on the reserved retry endpoint.
- [x] 1.2 Exercise all five refusal cases through their original real HTTP paths, retaining retry counts, rollback, publication, timeout and redaction assertions.
- [x] 1.3 Check repeated concurrent runs, formatting, lints, strict specs and the selected test names before publication.
