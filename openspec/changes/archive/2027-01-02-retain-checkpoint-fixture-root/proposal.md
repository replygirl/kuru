# Proposal

## Why

The [Windows x64 PR job](https://github.com/replygirl/kuru/actions/runs/53295940171/job/165050763418) rejected the recovery fixture's checkpoint store. It opened its project by a temporary path while the tool host separately canonicalized the path. The checkpoint identity includes the native path bytes.

## What Changes

- In `apps/kuru-tui/src/ui/runtime_tests.rs`, use one canonical project directory and the tool host's retained-root constructor for the file recovery test.

## Impact

Only the fixture changes. Keep identity checks, recovery assertions and test selection intact.
