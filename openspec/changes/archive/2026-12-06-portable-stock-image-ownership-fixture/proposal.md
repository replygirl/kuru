# Proposal

## Why

The non-owner test assumed the runner's `/bin/cat` had one hard link.
On a runner where it has several, admission fails before testing ownership.

## What Changes

- Select a root-owned system executable with one link in the Unix ownership
  fixture in `packages/kuru-delivery/src/ownership.rs`.

## Impact

The Unix test continues to exercise ownership and hard-link refusal separately.
