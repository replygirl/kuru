# Proposal

## Why

The publisher waited 26 minutes for metadata and another minute for downloads in [Release 52919305956](https://github.com/replygirl/kuru/actions/runs/52919305956/job/163904870823). It reads six package records on every poll for a single pending version and streams independent platform tarballs serially.

## What Changes

Keep a full inventory check immediately after each upload. During a visibility delay, poll just the missing version until a complete inventory can confirm it together with every prior version. Check independent public platform downloads together and retry only missing downloads. Keep every upload sequential and the launcher last.

## Benchmarks

| Loopback or deterministic metric | Before | After |
| --- | --- | --- |
| Metadata reads for an unconfirmed successful publish through all 25 checks, including initial inventory | 156 | 36 |
| Simultaneous platform downloads before the launcher | 1 | 5 |

Measured with `mise run //packages/kuru-delivery:test:npm:publish` by counting reads in the delayed visibility fixture and outstanding GET requests on loopback with a 50 ms response delay. The permanent test holds all five streams until every request arrives. Both implementations used the same ten minutes of simulated waits. A failed client still receives all 36 metadata reads during its shorter window.

## Impact

Only the existing npm helper, isolated publisher tests and release guidance change. Keep OIDC, client invocation, integrity checks, retry windows, refusal to replace newer versions and the final complete inventory check. This cannot eliminate the registry's own replication delay.

## Surfaces

- [ ] interactive — no new commands
- [x] deploy — existing post-publication npm job
- [x] integration — anonymous metadata reads and verified tarball downloads
- [ ] agent-behavior — unchanged
