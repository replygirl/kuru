# Design

## Context

Cargo's workspace table is inherited by every Rust package except the platform package. Its independent unsafe-code policy allows a small audited interop boundary. The delivery guard already scans manifests, repository configuration and Rust source for blanket escapes. CI has required Linux and Windows-target lint and native macOS jobs with shared toolchains and caches.

## Goals / Non-Goals

Use the compiler to identify panic sites, keep the existing package entrypoints and preserve test-only helpers. The proposal covers scope. This guard does not attempt to prove arbitrary code panic-free.

## Decisions

1. Keep the six denies in the workspace and repeat them in the platform table. Forcing that crate to inherit the workspace unsafe-code policy would make the audited interop impossible.
2. Configure Clippy's test allowances centrally. Limit additional exceptions to explicit test-only code and integration targets. Gating a crate by the presence of a test-support feature would also disable shipped code during ordinary all-features lint.
3. Reuse the repository guard for manifest inheritance, lint levels and command options. Inspect Rust attributes syntactically to limit exemptions to one reasoned statement. A text search for panic calls would confuse documentation, macros and methods belonging to unrelated types.
4. Run native macOS lint where the OS tools and bundle are already available. A new stand-alone runner would repeat installation and cold dependency builds. Select only applicable packages on pull requests.

## Risks / Trade-offs

- [Risk] An exemption expands to a larger body → Require a local statement and nonempty invariant. Let unfulfilled expectations fail ordinary strict lint.
- [Risk] Test-only permissions reach release tooling → Check production binary and helper fixtures independently, including the delivery tool under the tests tree.
- [Risk] Extra CI time → Reuse prepared targets, selected tasks and existing jobs. Check additional work relative to the existing job budget.

## Operational surface

The existing runners use the workspace Rust pin, their own selected target and prepared private package input. The change does not open listeners, introduce credentials or publish a release. Release acceptance does not rerun the macOS lint.

## Integration contract

Cargo and the pinned Clippy toolchain own the lint semantics. The repository guard checks committed input and reports paths. External compiler flags, generated attributes, indexing panics and human evaluation of an invariant's truth remain outside automatic enforcement.
