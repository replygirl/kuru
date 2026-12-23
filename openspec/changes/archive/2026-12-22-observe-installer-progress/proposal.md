# Proposal

## Why

A verified release can take more than a minute to arrive or decompress over an otherwise healthy connection or on a busy machine. The installers currently fail during that work. Windows can also report that recovery is still active while its trusted helper is publishing a result.

## What Changes

- Retain connection and stalled-transfer checks and bound the amount of data at every stage. Allow progressing release downloads to finish.
- End Windows copy and DEFLATE processing on EOF, declared framing or an explicit failure. Retain the trusted recovery helper until its process reports the outcome.
- Keep transport, staging, archive and installation identity checks intact.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `repository-delivery` — specify when release installation waits stop.

## Impact

Changes the compiler-free Unix and stock Windows bootstraps, their native tests and installation documentation. Current releases and historic installer fixtures stay immutable. No new runtime, service, setting or installed file.

## Surfaces

- [x] interactive — release installation progress and failure behavior
- [x] deploy — Unix and Windows shell bootstraps
- [x] integration — existing HTTPS release downloads
- [ ] agent-behavior — no changes to inference, tools or prompts
