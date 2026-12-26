# Proposal

## Why

Package sources can arrive in compressed archives whose paths and member counts come from an external author. Local, hosted and remote installation need a consistent answer about exactly which bytes are eligible for review.

## What Changes

- Add a bounded in-memory reader for gzip-compressed tar sources to the existing archive package.
- Account for every physical entry and reject unsafe names, links, ambiguous records and hidden trailing streams before exposing any files.
- Keep the archive package's locked dependency inventory accurate for the native engine cache.

## Capabilities

### New Capabilities

- `source-archives` — decode an untrusted source bundle into unique named files with fixed resource limits.

## Impact

The archive crate reuses the workspace tar and flate2 versions. The change affects its API, isolated tests, contributor notes, Cargo.lock and the existing encoder dependency inventory and its verification. Package discovery, network transfers and installation remain separate.

## Surfaces

- [ ] interactive
- [x] deploy — native build cache input inventory
- [x] integration — gzip and tar interoperability
- [ ] agent-behavior
