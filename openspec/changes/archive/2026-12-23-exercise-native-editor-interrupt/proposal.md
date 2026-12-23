# Proposal

## Why

The second Windows editor reaches its ready message but a raw interrupt byte leaves it waiting. The test needs to prove a native Ctrl+C reached this editor while Kuru and its observer remained attached.

## What Changes

- Establish processed input and normal interrupt delivery in the isolated Windows fixture through the platform test boundary.
- Have the second editor receive and acknowledge Ctrl+C before it exits unsuccessfully. Send a committed key and check the receipt in the native terminal test.

## Impact

Only the isolated ConPTY fixture and platform test support change. The real editor launcher, parent process signal settings, console restoration and draft checks stay intact.
