# Design

## Context

Help iterates BUILT_INS. The palette independently sorts equally ranked results. Two features on separate branches left /observe after /parents in the shared list, so the keyboard selection could disagree with the expected help row.

## Decisions

Move the registry records and preserve the existing ordering assertions. Keep /parts discoverable under state wording and retain both /mod completions. Exercise mode and part-model usage through the same real binary.

## Risks / Trade-offs

Changing the matcher could affect other valid completions. The fix is local to the catalog entries and leaves the matcher and dispatch untouched.

## Operational surface

The native terminal fixture launches Kuru on the runner with an isolated project, a local ephemeral loopback provider and synthetic credentials. Confirm the final session status once. No production service, installed version or permissions change.
