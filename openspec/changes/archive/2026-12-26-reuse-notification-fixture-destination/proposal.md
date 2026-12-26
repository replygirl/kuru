# Proposal

## Why

The real terminal settings test opens a new loopback port for each notification preference in one project. Destination review correctly stopped the second run, which was waiting for the composer.

## What Changes

- Keep the fixture's original scripted provider for the full notification matrix in `apps/kuru-tui/tests/support/notifications.rs`. Preserve independent terminal launches and every wire assertion.

## Impact

Test setup only. Keep destination consent active, including the separate destination-switch tests.
