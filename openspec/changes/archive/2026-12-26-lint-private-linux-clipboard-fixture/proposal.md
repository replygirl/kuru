# Proposal

## Why

The Linux clipboard test builds its private selection owner in the platform library under `test-support`. Clippy treats that helper as ordinary library code and rejects its assertions.

## What Changes

- Apply the private clipboard fixture convention to the gated `mod fixture` declaration in `packages/kuru-platform/src/clipboard/linux.rs`. Scope the allowance to the two assertion lints used in `linux/fixture.rs`.

## Impact

The production reader keeps all six panic restrictions. The isolated display tests, their failure conditions and CI tasks stay unchanged.
