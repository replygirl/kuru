# Design

## Context

Requiring every compiler output to fit an archive size chosen for a stripped release made test symbols and runtime counters part of the shipping budget. Windows also checked the current local image as if it were a replacement. The installed program, the compiler snapshot and the bytes accepted from a release each have different origins.

## Decisions

An explicit executable always takes the full production path with the original file, package, installer and updater. A developer test exercises its own bounded, independently copied program with instrumentation intact and updates it to a distinct bounded test payload. Verify publication by identity and content. Keep previous-release checks on the actual release artifact. Keep the Windows helper bound to the original loaded file and apply the archive limit specifically to the candidate, including recovery.

## Operational surface

Use existing native Linux, macOS and Windows jobs, pinned Rust, bundled Dolt and the ordinary app test target. No new listener, container, account, credentials or network service. The small replacement belongs only to an isolated local test. CI installation jobs and release acceptance select their existing platform binaries explicitly.

## Risks / Trade-offs

A successful local update could conceal an oversized shipping binary if the tests used the same evidence label. Report two different outcomes and require explicit shipping selections to pass packaging without fallback. Continue to check compiler input length, source identity and profile emission.
