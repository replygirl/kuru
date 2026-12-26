# Design

## Context

The permission evaluator binds the retained workspace, full manifest and configured routes. The unattended helper has its own unreviewed binding. Its fresh session can still remember a foreground answer.

## Goals / Non-Goals

Share selector resolution, approval requests and result types with ordinary hosts. Leave adapter addressing, app launch selection and saved grant storage outside this change.

## Decisions

1. Construct a new service with the existing checked binding and no persistent store access. Clearing the person's service on each request would alter the authority of an unrelated local session.
2. Decide whether grants are available inside the existing evaluator. An upstream ban on session answers alone would leave grant lookup reachable.
3. Keep the normal allow and deny path before the authority distinction. Overriding every rule with an ask would block explicitly allowed operations and add new interruptions.

## Behavioral surface

The matching service still requires a single named one-time answer for an ask. Both session and remembered approvals settle as an unresolved permission if a caller attempts to send them. The verified connector fixtures use temporary local files and synthetic answers.

## Risks / Trade-offs

- [Grant leakage] → Test two services on one binding against real file operations, including a fresh guest constructed after a persistent approval.
- [Privilege drift] → Reject a changed configuration or workspace with the existing binding checks.
- [Changed ordinary behavior] → Use the same fixture with the ordinary service before and after guest work.
