# Design

## Context

The macOS policy applies literal paths, including user spelling, and denies startup reads needed by some stock commands. Shell completion can wake the caller before scratch cleanup. The general file removal routine deliberately refuses symlinks.

## Goals / Non-Goals

Make ordinary restricted commands useful without extending authority to private state, launchers that escape a process group, or local services. Preserve the existing default, explicit retry, and strict removal of ordinary private stores.

## Decisions

Use a retained directory handle for the OS spelling of existing paths and require every root to satisfy the actual protected-name policy. Reject ambiguous roots at setup. Allow only the specific system reads demonstrated by native fixtures, and signals confined to the same sandbox. Clean disposable entries by their held parent without following them. Keep the cleanup reservation until process cleanup is known and release it before reporting a completed result.

## Risks / Trade-offs

Stock tools can change by OS version. Tests use real restricted launches, with and without the network option. Exercise a disposable directory containing a symlink to an outside sentinel. Keep checked store deletion tests intact. Report developer launcher limits to people and model callers.

## Integration contract

The existing macOS system launcher consumes an argument vector and policy parameters. No new service, credentials, persistent setting or protocol field is introduced.
