# Design

## Context

The history reader decodes stages but drops learned values. Including a value in each stage digest would spuriously mark unrelated tracks or miss a change in a mode without tracks. Note edit history joins wording changes with their marker at the same parent revision. The compensating write currently omits that marker.

## Decisions

- Project each learned field as its own logical change keyed by mode, owner when applicable and a recognized parameter name. Reuse existing group, count and byte limits. Treat missing values in earlier development rows as an empty map and refuse malformed fields.
- Share the construction of edit evidence with ordinary revisions. Write the new evidence for replaced wording under the checked current parent in the existing transaction. Store neither an additional copy of earlier text nor a new report. Keep all other decisions unchanged.

## Operational surface

Verify local CLI and terminal commands with isolated real stores. No network or provider is required.

## Integration contract

Private owner protocol 2.44 adds the learned-value key to the existing change list. A part's ID already belongs to the surrounding group. The mode's capacity has no owner ID. Historical rows keep their current encoding. Revert requests, receipts, history eligibility and correction visibility remain unchanged.

## Risks / Trade-offs

Adding a marker for an unchanged or absent row could imply a correction nobody made. Test retained, forgotten and restored rows separately, including stale confirmations. Prior reverts with no contemporaneous edit marker are not backfilled.
