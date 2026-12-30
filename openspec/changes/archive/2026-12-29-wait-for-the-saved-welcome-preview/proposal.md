# Proposal

## Why

Both Windows architectures saw the saved conversation arrive during the reduced-motion quiet check. The initial composer is ready before the asynchronous welcome lookup completes.

## What Changes

- In apps/kuru-tui/tests/windows_terminal.rs, require the saved public prompt and the recent conversations heading in a completed welcome frame before the existing draft and quiet checks.

## Impact

Windows coverage now verifies the actual welcome result after relaunch. The same timeouts, animation assertions and product code apply.
