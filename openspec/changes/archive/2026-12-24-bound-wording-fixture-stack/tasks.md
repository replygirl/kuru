# Tasks

## 1. Keep the existing wording coverage on the default stack

- [x] 1.1 Reproduce the failure and isolate the excessive fixture frame in `mode_memory_tests/wording.rs`.
- [x] 1.2 Separate repeated harness setup and catalog re-open checks while preserving all adoption, retention and repair assertions.
- [x] 1.3 Rerun the real-memory test on the default debug stack and check formatting and repository guards.

## Evidence

On Apple silicon the unchanged ordinary debug stack overflowed at
`mode_memory_tests::wording::launch_adopts_once_while_a_running_session_keeps_its_previous_wording`
after 35 successful tests in the serial runtime suite.
The local unoptimized poll frame for `exercise` alone reserved 779,824 bytes.
Setup of the second old session and the final catalog checks now run in their
own future lifetimes. The real harness, store, all assertions, cleanup and
native stack limits are unchanged. Both `mise run format:code` and the built
`kuru-delivery repo --root .` check passed.

The serial `KURU_TEST_SUPERVISOR_PREPARED=1 mise exec -- cargo test -p kuru-runtime --lib --all-features --locked -- launch_adopts_once_while_a_running_session_keeps_its_previous_wording --test-threads=1` rerun passed on the ordinary stack in 7.50 seconds, with the concurrent local panic-audit work and the same prepared test supervisor used by the failing run. No live project or larger stack was used.
