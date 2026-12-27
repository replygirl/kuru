## 1. Keep the actual test CLI within the private copy limit

- [x] 1.1 Measure a narrow Cargo test profile adjustment against the unmodified build with the same pinned instrumentation. Compare measured image sizes and compile cost, preserving debug assertions and overflow checks.
- [x] 1.2 Exercise the packaged install and update regression from Ubuntu job 160868200686 with the bounded input and native instrumentation. Verify the existing oversize refusal, independent copy, child profiles and offline conversations.
- [x] 1.3 Explain the test build cost and scope in `docs/development.md`. Run documentation and profile checks and inspect the proposed PR test plan.
