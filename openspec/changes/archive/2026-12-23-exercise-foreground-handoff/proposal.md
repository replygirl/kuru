# Proposal

## Why

The Unix terminal handoff currently depends on editor tests from another package. An independent platform build should demonstrate recovery from a stopped foreground child and restoration of the caller's terminal.

## What Changes

- Add an isolated PTY test in `tests/unix_attached.rs` using the existing workspace PTY dependency.
- Extend the platform process fixture with real foreground, stop, exit and terminal mode checks.

## Impact

One native Unix integration test and a Unix development dependency in kuru-platform. Keep the same line coverage gate and process implementation.
