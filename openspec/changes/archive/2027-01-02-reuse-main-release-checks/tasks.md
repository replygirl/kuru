# Tasks

## 1. Reuse main CI before release planning

- [x] 1.1 Check the dispatch commit against the full main push and current gate, exercising absent, unsuccessful, stale and conflicting evidence in fixtures and reading real GitHub results.
- [x] 1.2 Require both that check and the shared RustSec action before planning. Verify the workflow graph, lock checks, scanner cache scope and version commit recovery through delivery tests and tooling lint.
- [x] 1.3 Update release and contributor guidance and run documentation and strict change checks. The archive commit follows this one
