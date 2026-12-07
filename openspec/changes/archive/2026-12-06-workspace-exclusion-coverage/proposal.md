# Proposal

## Why

The workspace exclusion passed native Windows tests, but the combined line gate
reported 94.98%. Exercise how the retained boundary behaves across nested
reviews and an unavailable subscription credential store.

## What Changes

- Verify that nested instructions activate and revalidate for an ordinary
  sibling directory while captured configuration inside private state is omitted.
- Check path validation and missing-credential canary behavior with isolated
  fixtures.

## Impact

Focused tests for core, platform, and connectors. The existing coverage gate
applies.
