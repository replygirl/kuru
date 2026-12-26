# Proposal

## Why

When attached sessions began sharing the driver, the picker moved each session label before its checkout. A test for moved and missing checkouts still looks for the previous adjacent strings.

## What Changes

- Assert complete status, label and checkout sequences in the rendered picker in `apps/kuru-tui/src/ui.rs`.
- Keep the filter and selection assertions, the wide character and the escaped newline.

## Impact

No extra test invocation or change to session behavior. The change this record
is filed with makes no edit to `apps/kuru-tui/src/ui.rs`. The complete sequences
arrived with the picker itself, when sessions began resuming against a checked
checkout (#394).
