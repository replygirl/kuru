# Tasks

## 1. Synchronize the native readiness regression

- [x] 1.1 In `packages/kuru-memory/src/service.rs`, capture the published `OpeningDatabase` count at the test-only `copy-end` barrier. Release it and require a higher published count while holding `supervisor-spawned`. Preserve the first-spawn timeline, stall and cleanup assertions.
- [x] 1.2 In `packages/kuru-memory/src/open_timeline.rs`, keep the Tokio runtime scheduling the publisher during an active Unix fixture hold. Verify the real owner regression with one Tokio worker, the existing held-owner readiness test and the activity publisher’s progress test. Record local results and link the failing CI job.

## Observed results

- On macOS arm64, `mise run //packages/kuru-memory:prefetch` and the focused `cargo test -p kuru-memory --lib --all-features --locked` run through pinned mise passed. The run selected `creation_progress_continues_until_the_held_stage_engine_spawn`, `readiness_deadline_names_the_owner_event_it_was_held_at`, and `a_publisher_spaces_progress_writes_and_always_writes_the_latest` with `KURU_TEST_SUPERVISOR_PREPARED=1`. All 3 passed. The first spawns its real owner with `TOKIO_WORKER_THREADS=1`.
- The preceding PR head `cfdb12497b7edd3639096e2c663bca10ecd508ee` timed out observing a new count while the owner was held at its first supervisor spawn. The job recorded `OpeningDatabase` and count 22. [Linux ARM failure](https://github.com/replygirl/kuru/actions/runs/47761711608/job/146438436637)
