# Design

## Context

The release matrix already selects the complete signed candidate for each target. Ordinary native CI has one shipping executable per host. Each operating system has a terminal driver and an isolated offline demo path.

## Goals / Non-Goals

Use only the currently selected native bytes and the release package constructor. No public registry request, subscription credential, runtime download or new runner matrix is required.

## Decisions

- Generate the wrapper from the stable version and complete target catalog. Build only the matching carrier in each native test. Packaging five real binaries separately on each runner would multiply compression and network cost. Require the same manifest, executable name, selector, bytes and archive modes as the complete package set.
- Exercise the installed launcher after the loopback registry stops. Running a copied image directly would miss lookup, package-specific ownership and stream behavior.
- Use the existing native installation and staged verification jobs with their selected checkout and input. A second manual workflow would permit the release and proof to drift apart.

## Risks / Trade-offs

- [Local package manager state] → Give the client fresh configuration, cache, user and prefix directories. Disable lifecycle scripts. Bind the registry to an ephemeral loopback listener and reject authorization.
- [False terminal evidence] → Wait for a completed frame and normal exit through the platform's real PTY driver, with bounded diagnostics and cleanup.
- [Wrong build] → Check the candidate version, target and release checksum and compare installed bytes before running Kuru. Avoid generic target aliases left by other builds.

## Operational surface

The package setup step selects the pinned Node and npm binaries. Ordinary CI uses the installed or packaged release input. Staged legs consume the archive from the same immutable release candidate. Keep previous-release update and staged signature checks. A failing leg is retried against the original candidate and cannot change registry or release state.

## Integration contract

The test registry advertises the package metadata and exact native package for the selected client. The client must request the stable launcher and one matching carrier. Test launch invocations pass arguments directly through the shipped wrapper with a fresh offline data directory. Install failure, unexpected downloads, differing bytes, bad status, missing terminal output or cleanup errors fail the leg.
