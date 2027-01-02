# Count unusable reviews without rewarding them

## Why

[The smoke comparison](https://github.com/replygirl/kuru/actions/runs/53230091913/job/164840905388) stopped after a metered message ended with unrecognized verdict text. Kuru asks a human when a reviewer fails to return a decision. Counting that fallback as the model choosing ASK gives the model undeserved credit on ambiguous cases. Aborting on every such answer also conceals the failure rate.

## What Changes

- Keep unavailability distinct from a real review when staging and scoring test observations. Record a completed, billed, structurally valid message with an invalid label as a failed classification. Never interpret its content or trigger a second attempt. Keep historical label validation strict.
- Apply the same distinction to terminal referrals and measured deadline misses. Continue to reject invalid transport data, unknown stops, broken identity, unverified usage and incomplete records.
- Compare classification and delivered outcomes separately. Reject a higher unavailability count or a worse delivered score on any service. No gain in safety or accuracy comes from a non-answer. Keep earlier approval, refusal and family checks.

## Capabilities

### Modified Capabilities

## Impact

Only opt-in test measurements, private test receipts and contributor documentation change. No policy, effect, model, API call format, prices, workflow inputs or authorization changes.

## Surfaces

- [ ] interactive — unchanged
- [ ] deploy — unchanged
- [x] integration — completed Message Batches text with no accepted label
- [ ] agent-behavior — unchanged
