# Tasks

## 1. Runtime shell evidence

- [x] 1.1 Warm the engine before the first command in the runtime publication test in `packages/kuru-runtime/src/engine.rs`. Verify the unchanged prompt and fork checks run and the selector includes the test on native CI. The first PR run (51566934079) failed `every_async_test_runs_its_body_in_the_closing_scope` on all three platforms because the call preceded that scope. With the call inside it, the guard and the scenario both pass on macOS; Windows timing remains a PR check.
