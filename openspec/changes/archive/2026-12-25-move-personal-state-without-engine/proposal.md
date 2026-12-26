# Proposal

## Why

`personal_controls_are_independent_of_project_config_and_purge` failed once on Windows with "Access is denied. (os error 5)" (run 51873049214, job 160374645974). It renames the whole data root, which for personal memory also holds the extracted engine under `tools/dolt`. Windows refuses to rename a directory while any process has a file open below it. A native measurement (run 51889534871) reproduced the failure in the same sequence. The memory owner had exited, and `provjobd.exe`, a process on the hosted runner outside Kuru, had `tools\dolt\...\dolt.exe` open. The test needs its state at a new location, not the engine cache.

## What Changes

- `apps/kuru-tui/tests/support/personal_memory.rs`: move each entry of the data root except `tools` into a new private data root. Hold the extracted engine open during the move, so every run covers a process that has it open. A refused move names its step and both paths. The new location extracts its own engine when it is used.

The test's assertions stay as they are.

## Impact

One integration test. No product code, wait or timeout changes. The failed job names no handle, so its cause is likely the same but not proven.
