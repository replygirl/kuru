# Proposal

## Why

In Windows coverage job 158871809515 the activation task cancelled successfully but its private stage remained. The unheld fixture runs Dolt directly from the directory it expects to remove immediately, so its file lifetimes depend on execution of a native image and differ from cold provisioning.

## What Changes

- In `packages/kuru-memory/src/provision/native_tests.rs`, use the same extracted ZIP for both sides of cancellation during checked recovery. Keep native locking, the held license, checked no-move, task abort and immediate removal assertions. Check the container and retention report too.
- Keep the full bundled probe, held-image, recovery and retention tests. No changes to runtime cleanup, its deadline or test selection.

## Impact

Only the Windows cancellation fixture changes. Its unheld case no longer launches an extra engine from the candidate.
