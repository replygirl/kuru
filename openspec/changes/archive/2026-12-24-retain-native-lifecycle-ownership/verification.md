# Verification

## 1. Native ownership

- [x] 1.1 @equivalence (agent) Run existing native platform suites unchanged on the host -> Process cleanup and file identity scenarios keep their behavior.
- [x] 1.2 @unit (agent) Check malformed component or interrupted observation paths -> Rejection leaves all held resources and unrelated paths intact.
- [~] 1.3 @integration (agent) Check the Windows code and existing private IPC fixtures -> defer: Both Windows architectures passed Clippy. Only a Windows runner can execute overlapped named-pipe operations and the console-title rejection fixture.
- [x] 1.4 @integration (agent) Check static and repository policy -> Existing package and Cospec checks pass.

## Source audit

- A retained directory requires a checked absolute path with an opened root. Consuming tree removal requires a real retained parent and the original child. The component parser must reject an absent component before opening, creating or deleting anything.
- Unix process snapshots read a bounded stderr prefix and inspect the exit of the owned child. A cancelled membership query still belongs to the same group. Termination authority stops at disarm or reap. The spawn mutex serializes work only and carries no mutable data.
- Windows argument and key encoding appends a terminator before removing it for quoting. Environment key checks precede the special drive-prefix offsets. Path conversions pattern-match the corresponding verbatim prefix before trimming it. Console and image buffers reject incomplete native lengths before indexing. Pipe writes cap each operation to the source length and use owned buffers for completion. Fixed-width filesystem identities are copied from the native component fields.
- No expansion of the audited Windows interop allowance or platform unsafe policy is needed.

- A missing terminator fails before a Win32 console title call, even for an empty native slice. The native assertion test uses only invalid input. A Unix reap without the retained exit observation returns `NotExited` without calling `wait`. The ordinary path obtains the observation before any such call.

## Host observations

`mise run //packages/kuru-platform:test ::: //packages/kuru-archive:test` on macOS Arm64 passed all 158 applicable platform and 9 archive cases. The platform task declares its own two-thread ceiling for these small independent fixtures. The outer task graph and Cargo builds used one worker. Native filesystem refusal, owner cancellation, process-group cleanup, signal-before-reap and concurrent descriptor isolation all passed. The new empty-component check exercised both publication policies with an invalid source and an invalid destination, then refused removal while preserving the original file identity. Windows-only test binaries ran zero cases on this host.

`mise exec -- cargo clippy --locked --no-deps -p kuru-platform -p kuru-archive --lib -- -D warnings -D clippy::unwrap_used -D clippy::expect_used -D clippy::panic -D clippy::unreachable -D clippy::todo -D clippy::unimplemented` passed on the host. The production directory handle invariant is reviewed on its direct binding. No unsafe boundary changed.

`mise run //packages/kuru-platform:lint ::: //packages/kuru-platform:typecheck ::: //packages/kuru-platform:lint:windows ::: //packages/kuru-platform:lint:windows-arm64` passed in 102.89 seconds, including native host and both Windows architectures under the pinned Rust toolchain. The target-specific field borrows and the new invalid-title test compile. Native named-pipe execution and the console call still require Windows.
The delivery source contract `launch_bounds_take_their_recorded_derivations` and five repository checks passed on the combined checkout. The host and Windows-target checks retained the package's existing unsafe-code boundaries. Strict validation preceded archival. No Windows execution is inferred from target lint.
