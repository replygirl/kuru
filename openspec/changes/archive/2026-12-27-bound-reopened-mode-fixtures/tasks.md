# Tasks

## 1. Keep the reopened mode tests on the default stack

- [x] 1.1 Split the shared fixture in `packages/kuru-runtime/src/tests/builtins.rs` into smaller phases and compare the unoptimized native frame reservations before and after.
- [x] 1.2 Keep the IFS, Jungian, Polyvagal and Freudian reopen scenarios and cleanup intact. Run all four against isolated Dolt, then check runtime formatting and lint.

## Evidence

Windows x64 job 161333292638 reported a stack overflow in `previous_ifs_session_replays_direct_relationship_but_new_work_requires_support`. Native Windows confirmation awaits CI.

On macOS arm64, the package test task compiled the runtime at `opt-level=0`. From the function prologues in `llvm-objdump`, the IFS test body, upgrade and reopen poll frames reserved 47,488, 191,776 and 406,048 bytes before the change. They now reserve 3,024, 29,040 and 161,744 bytes. Setup and replay add 140,688 and 118,048 bytes respectively in separate phases. The largest sum of these nested frames fell from 645,312 to 334,496 bytes, excluding the runtime and cleanup wrappers. The later retirement check uses a separate 66,400-byte frame.

The Jungian inner caller fell from 125,488 to 21,584 bytes. The Freudian and Polyvagal inner callers each fell from 89,424 to 21,584 bytes.

The four exact reopen tests passed in 8.55 seconds with the default stack and isolated Dolt using `mise run //packages/kuru-runtime:test`. The original driver shuts down and leaves scope before replay. The checks retain mode switching, private notes, replay without a provider call, retirement and undo.

`mise exec -- cargo fmt -p kuru-runtime --check` and `mise run //packages/kuru-runtime:lint` passed on the host.
