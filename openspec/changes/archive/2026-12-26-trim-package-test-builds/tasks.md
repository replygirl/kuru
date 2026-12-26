# Tasks

## 1. Reduce time until the first selected test

- [x] 1.1 Scope the Cargo override to each library test invocation. Run selected real tests through the two owning tasks and record the observed build times.
- [x] 1.2 Document the scope and verify the shared profiles and packaged application checks remain unchanged with a scoped diff and repository validation.

## Observations

Both selected core tests passed with a 2m 46s test build. Both selected
memory checks passed against the prepared supervisor after a 4m 25s test
build. These are local timings with two build jobs and a shared cache, not
a controlled benchmark. The root Cargo manifest, workflows, application and
delivery package have no diff. Formatting and tooling checks passed.
