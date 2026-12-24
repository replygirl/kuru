# Proposal

## Why

The busy account test stopped draining the terminal as soon as it sent the prompt. A full output queue could prevent the turn from reaching the held HTTP request.

## What Changes

- In `apps/kuru-tui/tests/support/accounts.rs`, observe the busy frame and submitted turn before waiting on the provider barrier.

## Impact

One additional assertion in the existing fixture. Keep the same bounded provider, timeout and account interactions.
