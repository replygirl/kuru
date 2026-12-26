# Design

## Context

The gateway already authenticates messages and can attach to the current driver. A scheduled purpose uses the same authority but has no approver listening.

## Goals / Non-Goals

Preserve attribution, ordinary peer behavior and deny precedence across the standalone and attached paths. OS registration and delivery control stay with the surrounding scheduler work.

## Decisions

- Add a closed check-in selector to the existing permission evaluator. The normal ask is answered only by the exact prior opt-in. Allow creates no opt-in. An explicit deny blocks even with that grant.
- Keep the trigger in a default-absent boolean on the checked source, use a distinct deterministic event namespace and journal format 8 for scheduled text, and require the marker on replay.
- Check the active configuration before admission or attached reservation. Keep the host's ordinary channel isolation and disable interactive review. Preserve the existing limits and history scope of the chosen sender.

## Risks / Trade-offs

A stale reader cannot understand a new scheduled origin. Retain deny-unknown decoding, reject unknown journal versions and move the service minor. Historical unscheduled sources omit the marker.

## Operational surface

Show scheduled origin separately from message text in history and exports. A person can see why a turn appeared without displaying a platform account or a control token.

## Integration contract

Protocol 2.40 carries the optional scheduled bit in the existing source. Public turn dates and existing SQL columns stay unchanged. Untrusted message text cannot set the bit.

## Agent behavior

Each built-in mode selects its own speaker and uses its established instructions. Run the existing offline safety cases via the same scheduled channel driver. No prompt changes, private history concatenation or added action authority.
