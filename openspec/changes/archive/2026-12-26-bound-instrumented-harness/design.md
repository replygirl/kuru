# Design

## Context

The failure concerns the Cargo input, before the test strips the private
copy. A release archive has a separate size limit. The Ubuntu app worker
already omits debug line tables. Instrumented tests still need the source
maps and counters from the same executable.

## Decisions

Compare code generation for a linked library using the existing Cargo
test profile. Measure the affected compiler image and the cost of a
rebuild. Preserve the fast package test path where the library is itself
the subject, following the core and memory tasks. Keep the normal release
profile, verifier and the full test inventory.

## Risks / Trade-offs

A dependency change can slow a cold build and a package edit. Keep the
override narrow, record the measured cost and exercise the actual native
installation on the proposed tree. Test assertions and arithmetic checks
remain enabled.

## Operational surface

This uses the pinned Rust and LLVM tools on native runners. Linux x86-64
reported the failure. The local comparison is macOS Arm64. The existing
Windows, macOS and Linux test targets keep their normal instrumentation
policy. Tests run in private fixture directories with synthetic endpoints
on loopback. No new socket, connection limit, container, credential or
release step is involved.
