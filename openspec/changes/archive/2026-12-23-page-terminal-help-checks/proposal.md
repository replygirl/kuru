# Proposal

## Why

A larger command catalog moves file and memory help onto earlier transcript pages. The terminal session test incorrectly assumes several entries stay visible together on a particular page.

## What Changes

Exercise completed help frames across a bounded scroll in `apps/kuru-tui/tests/terminal.rs`. Retain all command checks and the return to the newest page before dispatch.

## Impact

No product behavior or workflow change. One existing PTY fixture checks the full required set at the original dimensions.
