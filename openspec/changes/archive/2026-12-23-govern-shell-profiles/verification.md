## 1. Configuration and trust [critical]

- [x] 1.1 @integration (agent) Select shell settings through layers, the CLI and managed constraints -> Precedence, schema, final leaf provenance and locks agree.
- [x] 1.2 @integration (agent) Change a repository-supplied profile or cache root and reopen prior grants -> The changed authority cannot reuse an earlier trust or permission decision.

## 2. Checked tool dispatch [critical]

- [x] 2.1 @integration (agent) Exercise shell and background start with missing enforcement and old grants -> Both identify the requested profile and refuse before writes, including on an unattended allow path.
- [x] 2.2 @regression (agent) Exercise an ordinary unrestricted command -> Its output, cleanup and default authority remain visible.
- [x] 2.3 @integration (agent) Reject ordinary permission denial, a stale answer, a closed sender and an attempted persistent exception -> None of them launches an unrestricted command.
- [x] 2.4 @runtime (agent) Exercise a rewritten command and one-use exception -> The checked command runs exactly once. Its result names the exception, the next call stays restricted, and no remembered grant appears.
- [x] 2.5 @eval (agent) Inspect the actor-facing catalog and outcome of a restrictive proposal, including a forged profile argument -> The actor sees the effective setting and refusal. The proposed argument does not grant a wider scope.

## 3. Human feedback [critical]

- [x] 3.1 @e2e (agent) Query and change the session profile, use the inline shell and approve one retry in a real terminal -> The decision shows whether the command started. The next invocation remains restricted.
- [x] 3.2 @e2e (agent) Run the CLI with a locked or unattended restrictive selection -> A fixed reason is visible and no command runs.

## Observed evidence

- Base `5e423b226`, macOS arm64, isolated project fixtures. `mise run //packages/kuru-core:typecheck` and `mise run //packages/kuru-core:test` passed all 270 cases. `shell_authority_follows_layers_cli_and_managed_locks` compared two changed authority digests, checked a CLI leaf and rejected a managed conflict. The same test rejected unknown settings, bad types, duplicate roots, parent traversal and relative roots.
- `mise exec -- cargo test -p kuru-connectors --locked --all-features --lib -- permissions:: jobs:: tool_result:: shell` passed 67 cases. One owned child fixture was ignored as a standalone test and invoked through its parent. The shell profile fixtures observed changed grant bindings, startup refusals with no marker or job, an invalidated reply after switching away and back, rejected Session and Always answers, a closed sender and one approved real background command. The returned job, later status and a clipped foreground result retained the one-use note.
- This stage implements refusal on all hosts. These checks do not prove native confinement. OS-specific policy, packaged launch and kernel denial checks belong to the enforcing platform changes.

- `KURU_TEST_SUPERVISOR_PREPARED=1 mise exec -- cargo test -p kuru-runtime --locked --all-features --lib -- control::review:: engine::user_shell:: every_async_test_runs_its_body_in_the_closing_scope --test-threads=1` passed all five. Even an initial headless connection with all ordinary review rights received no one-off request. The registered terminal alone could decline the offer, and could neither delegate nor remember it. Snapshots contained no command.

- `KURU_TEST_SUPERVISOR_PREPARED=1 mise exec -- cargo test -p kuru --locked --all-features --lib --test cli --test terminal -- shell_profile composer_shell:: commands::tests:: cli::help::tests:: permission_ --test-threads=1` exercised the real PTY. The actor case displayed the rewritten `printf checked >> calls`, ran it once and counted one hook call. An inline approval only appended `direct` once and a later denial made no change. The managed test correctly prevented the write but initially failed its frame assertion because the phrase describing a withheld launch wrapped. The fixed reason now begins on a separate line.
- Host lint and typecheck passed in `kuru-core`, `kuru-connectors`, `kuru-runtime` and `kuru`. The repository checks and Windows target connector and runtime lint passed. Cargo retried stale shared-cache predictions for files absent from this branch.

- Repeating the app command with the additional `tool_cards_show_data_by_shape` filter passed 26 app checks, two CLI cases and eight native terminal tests. The locked 100-column terminal refused the incompatible switch, showed the full pre-start reason and ended with neither a prompt nor the marker file. The 112-column test passed both the rewritten actor call and the inline call. The CLI refused an unknown profile and the unavailable launch. No tool arguments could widen either scope.
- Windows-target app lint passed. The first formatting check identified two public reference tables. `mise run //apps/kuru-docs:format:fix` reformatted them.

- After adding the existing stock PowerShell warm-up to the new job fixture, `jobs::tests::shell_profile_refuses_before_start_and_binds_one_unrestricted_attempt` passed again on macOS. `mise run --jobs 1 //packages/kuru-connectors:lint ::: //packages/kuru-connectors:lint:windows ::: format:check ::: lint:tooling ::: docs:check ::: cospec:managed:check` passed, including the public build, local links, anchors and content.
- Native Windows, Linux and the combined coverage gate remain CI checks on this macOS worktree. No provider account, release publication or external service was used.
