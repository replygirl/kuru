# Proposal

## Why

Native CI needs to detect regressions in local review without downloading the optional model. A tiny quantized example can check how the embedded engine handles a fresh request and later tokens.

## What Changes

- Add an in-memory CPU fixture under `packages/kuru-connectors/src/permissions/local` that exercises the same projection, attention and decoding path.
- Compare a cached continuation with an independent full pass and check that a fresh session starts empty.

## Impact

The test runs in the connector suite with synthetic tensors. It needs no network or external weights and changes no production behavior.
