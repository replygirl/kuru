# Design

## Context

Kuru already verifies exact release and engine payloads. Source archives can have other ordinary files and a containing directory from the hosting service.

## Goals / Non-Goals

Bound input, expansion and record counts, and give the caller safe relative names with unchanged file bytes. Archive processing has no filesystem effects. The importer owns manifest policy and host identity.

## Decisions

- Decode one gzip member with a bounded reader. Retain one expanded buffer and index file ranges so a request for one manifest needs no second copy of the archive.
- Read physical tar records using the workspace parser. Check every original entry, including unused files, before exposing the index. Extraction to a scratch directory would introduce another filesystem authority boundary.
- Accept regular files, directories and an optional leading inert global comment as used by source exporters. Reject extensions that redirect an entry, change its size or conceal a second physical name.
- Include new locked dependencies in the existing encoder cache inventory because the build guard follows all dependencies of the archive crate.

## Integration contract

Callers supply the input bytes and limits. A successful decode exposes relative names, byte slices and optional comment metadata. Paths never become local targets. Fixtures write complete archives using the pinned builder and include physical duplicates and bad records.

## Operational surface

The Windows ARM engine input job keeps its existing runner, trust boundary, tools, target and key calculation. Only the dependency names hashed from the lockfile change. The reader opens no ports, makes no requests and uses no credentials.

## Risks / Trade-offs

- A source exporter may attach unsupported metadata → return an error before review and document the portable subset.
- A crafted gzip stream may expand far beyond its advertised length → count actual bytes during decompression and verify the end of both formats.
