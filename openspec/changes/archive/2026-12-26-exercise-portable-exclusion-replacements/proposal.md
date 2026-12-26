# Proposal

## Why

The exclusion test keeps a live handle to the private leaf when it tries to rename the enclosing tree. Windows can refuse that rename before the test checks whether a replacement inherits access.

## What Changes

- In `packages/kuru-platform/src/fs/exclusion.rs`, exercise a bound leaf replacement and a separate observed tree replacement. Keep each reservation alive while moving its deepest retained directory.

## Impact

The filesystem fixture uses temporary private directories on each host. Production filesystem behavior and the CI configuration stay unchanged.
