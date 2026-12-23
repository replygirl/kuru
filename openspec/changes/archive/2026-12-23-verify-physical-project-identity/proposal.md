# Proposal

## Why

Account approval uses the physical store identity returned by the memory
facade. A caller with a different canonical scope must never obtain it.

## What Changes

Extend the real facade fixtures in `packages/kuru-memory/src/facade.rs`
to check local and attached identity, including a foreign project refusal,
two connections to one owner and an owner restart.

## Impact

Test-only coverage through the existing memory suite. No provider access
or change to the service, authority checks or scheduling policy.
