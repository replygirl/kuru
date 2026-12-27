# Tasks

## 1. Review snapshot privacy

- [x] 1.1 In `packages/kuru-runtime/src/control/review/tests.rs`, reproduce the false match with a public identifier containing the private path fragment. Compare the attached client's complete public snapshot before and during review, and run the review tests to verify one-time acceptance, denial and refused delegation.

## Evidence

On macOS, changing only the public session ID made the old substring check fail with the same error as [Windows x64](https://github.com/replygirl/kuru/actions/runs/52086001312/job/161053975489). With the same ID, all three review tests passed. The public snapshot stayed identical and the review channel remained empty for the second connection during and after both decisions. Repository formatting and runtime lint passed locally. Native Windows verification runs in CI.
