# Proposal

## Why

Ubuntu coverage failed with `ETXTBSY` when the lifecycle lease test launched a
script it had just written. A concurrent fork can retain a writable descriptor
until exec, preventing Linux from starting the script.

## What Changes

- In `packages/kuru-memory/src/server_tests.rs`, launch the same FIFO reader
  through the system shell directly. Keep the live child, its injected
  observation error and the checks for lease retention and release.

## Impact

One Unix test fixture changes. Production code, waits and coverage gates stay
unchanged.
