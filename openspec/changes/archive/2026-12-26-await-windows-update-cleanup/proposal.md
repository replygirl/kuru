# Proposal

## Why

The Windows ARM64 preflight observed a retained receipt after replacing a large
local build. The helper logs completion even if it saved a pending receipt, and
the test currently inspects files before collecting its final trace.

## What Changes

- In `packages/kuru-delivery/tests/windows_update.rs`, retain the bounded Job
  wait and check that the helper reached cleanup after parent exit. Report the
  decoded trace, receipt phase, operation match and presence of both files on
  unexpected retention.
- The helper's terminal phase correction belongs to
  `report-pending-windows-image-cleanup`.

## Impact

Windows updater fixtures only. Existing process ownership, time limits, receipt,
identity, recovery and candidate-execution checks remain in force.
