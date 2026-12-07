# Tasks

## 1. Shared speaker labels

- [x] 1.1 Extract `speaker_label` from `View::actor_name` and keep every existing call site on it; verify existing live-label tests pass unchanged.
- [x] 1.2 Add `Item::speaker` and a label resolver parameter to `from_page`, `append_turn` and the page installs; verify persisted entries use the resolver and unknown ids use the 16-character prefix.
- [x] 1.3 Pass the view roster from `apply_public_read` (newest, restore, older, newer, search) and the initial view projection; verify no call site labels with a raw id.
- [x] 1.4 Add `Transcript::relabel` and call it from `apply_runtime` and `Event::Relationship`; verify a rename updates earlier replies.

## 2. Review follow-up

- [x] 2.0 Rebuild the `kind · members` label for persisted relationship replies through `transcript_label`, push replies with their speaker (`push_speaker`), skip `relabel` for unchanged snapshots and unify the scope wording; verify with `relationship_replies_keep_their_composite_label_after_reload`.

## 3. Regression tests and checks

- [x] 3.1 Add transcript and view unit tests for live label preservation after `install_newest`, older-page labels, relabel on roster change, fallback consistency and restore; verify the persisted-label tests fail on the previous code.
- [x] 3.2 Add a real-store runtime test that re-reads a persisted turn and shows the part name; verify it passes.
- [x] 3.3 Run format, TUI tests, lint, Windows lint, typecheck, docs, cospec validate and managed checks; record observed outcomes.
- [x] 3.4 Verify full PR CI on the exact pre-archive head, record the evidence, and archive the change.

Observed (local, worktree at b1339bdc plus this change): format:check, lint:rust, lint:windows, typecheck, docs:check, cospec:validate and cospec:managed:check all exit 0. `mise run //apps/kuru-tui:test` exits 0 with 451 passed and 0 failed after the review follow-up (450 before) across all targets (the earlier run's single failure was the updated assertion below). One existing test, `runtime_adapter_projects_real_relationship_completion_and_sanitized_route` in `tests/ui_runtime.rs`, asserted the raw UUID as the restored label (the defect itself); it now expects the roster name.

Observed CI: PR 280, head 24118cda, run 39449472581 completed. Every job passed (native coverage partitions and merges on Linux, macOS and Windows x64, Windows arm64 behavior, memory partitions, installation and update, format, lint, typecheck, docs, tooling, cospec) except `quality / RustSec advisories` (job 118720117618), which fails on advisories added to the database on 2026-10-14 for transitive rustls 0.23.45 and zip 8.6.0 and fails the same way on every PR off main; `quality-gate` and `ci-gate` fail only through it.

Observed CI after review follow-up: head 2195c9da, run 39461190875 completed; every job passed (all native coverage partitions and merges, installation and update, memory partitions, format, lint, typecheck, docs, tooling, cospec) except `quality / RustSec advisories` and its dependents `quality-gate` and `ci-gate`, blocked by the pending dependency fix on main.

The integrated TUI on macOS arm64 passed 23 focused tests, with 0 failures and 184 filtered. The pinned mise run used Cargo with `-p kuru --lib --all-features --locked` and selected the transcript, persisted-speaker, and real-memory notice tests after package-owned Dolt prefetch. The tested `cf5c229d` tree is identical to its merge with main at `cfdb1249`. The final pre-archive head also includes the three locally passing readiness fixture tests recorded in `memory-readiness-fixture-synchronization`.

Full PR CI passed on pre-archive head `1c4ce3e35ab6791ca0c79a96b8f2f5d3b1510586`, based on main `5c7fad291f8b6faebdb2f0b78380dcb45a8514dd`. All 62 applicable jobs passed and 4 were skipped. The archived head requires a separate full CI pass before merge. [Pre-archive CI](https://github.com/replygirl/kuru/actions/runs/47765231648)
