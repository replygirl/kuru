# Tasks

## 1. Agreement revision after resume

- [x] 1.1 Bound the debug frames in `packages/kuru-runtime/src/tests/agreements.rs`. Compare the unmodified and revised binary, then verify real memory, party visibility, replay and refusal in the agreement fixtures with the usual stack, host lint and formatting.

## Evidence

Windows job [160703094823](https://github.com/replygirl/kuru/actions/runs/51975157736/job/160703094823) reported that `tests::agreements::one_member_can_revise_after_resume_and_only_current_parties_see_the_terms` overflowed its stack and exited with `0xc00000fd`. The unmodified local tree matches the job's PR head `7865b536761affeabd1137ca7a01a6a912e7c91c`.

The same isolated test passed before and after the change on arm64 macOS. In the ordinary unoptimized test build, `nm -C` and Apple `llvm-objdump` showed the `revise` poll frame reserving 649,888 bytes before and 247,872 bytes after. The new opening helper reserves 42,832 bytes and the enclosing test future's poll frame fell from 63,712 to 16,592 bytes. These figures describe individual local frames. Native Windows confirmation remains a hosted check.

With the prepared memory supervisor and the usual stack, all eight `tests::agreements::` cases passed serially against isolated stores. The revision fixture still opened five harnesses and checked competing votes, private terms, exact replay without new requests, loss of access and a refused vote in a fresh session.

The `//packages/kuru-runtime:lint`, `format:code` and `cospec:managed:check` mise tasks passed. Workspace coverage was outside this focused fixture check.
