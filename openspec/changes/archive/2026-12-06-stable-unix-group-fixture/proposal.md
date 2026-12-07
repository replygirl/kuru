# Proposal

## Why

A shell waiting for its child can exit successfully when the child is killed before the shell receives the same group signal, making the coverage test's signal assertion race on scheduling.

## What Changes

- Synchronize the Unix process group fixture after starting its child and keep the root alive until signalled, retaining the signal, group settlement and reap assertions.

## Impact

Only the existing delivery coverage unit test changes; no runtime behavior or CI configuration changes.
