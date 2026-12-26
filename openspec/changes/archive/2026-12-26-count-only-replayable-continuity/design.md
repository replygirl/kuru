# Design

## Context

A stored group can only be replayed with a matching owner and intact assistant content. The previous replay counter lost information at a refusal or live tool boundary and also counted history that could never apply to this request.

## Goals / Non-Goals

Keep private continuity optional. Keep the provider route, plain history, and live handshake authoritative. No schema or credential changes.

## Decisions

Reject orphan native capture. Treat a blank summary as a reason to skip optional storage for the whole group, preserving positional counts. Exclude other owners and deliberate redaction before counting missing or oversized groups. Carry omission counts with the existing live anchors so an ongoing tool exchange cannot count its own new material as missing. Count refused optional groups once.

The live consultation channel uses a distinct `#consult` suffix. Keep that channel for active tool calls, while binding saved groups to the actual participant. Match the exact expected channel before doing so. Unrestricted sent mail keeps the author's wording under the existing history policy. The recipient's private consultation material remains separate.

## Risks / Trade-offs

A malformed record still takes the ordinary history path. Test missing companions separately from owner changes. Exercise the actual request shape at refusal and continuation to prevent double counting or leaking opaque material.
