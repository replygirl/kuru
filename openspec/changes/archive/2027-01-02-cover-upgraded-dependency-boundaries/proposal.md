# Proposal

## Why

The first Ubuntu coverage merge on Rust 1.101.0 measured 287,986 of 304,081 lines, 891 short of the 95% gate. Its line exports identify untested failure cases at dependency and process boundaries.

## What Changes

- Exercise install, release evidence, packaging, process and tool failures in delivery and platform tests with private fixtures.
- Cover invalid and interrupted store, service and session operations with existing memory and runtime test support.
- Test validation, permissions, authentication, provider and terminal boundaries in core, connectors, gateway and TUI tests, with fake inputs and local transports.

## Impact

These are tests of existing contracts. Keep application behavior, source selection, instrumented code, release authority and the per-OS line metric intact. No paid requests, user accounts or external publication.
