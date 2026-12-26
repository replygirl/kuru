# Design

## Context

A static step can stop fitting after admission, restoration or earlier dream proposals. Retrying it loses all other work. A changed live record also strands rejection even when the candidate and its original proof remain intact. Separately, a skipped session field is never reloaded on reclaim.

## Decisions

- Evaluate each effect-bearing step on a scratch roster in the original order. Preserve previous stages on a conflict and emit a fixed, screened refusal. Reject malformed evidence and invalid stages as before. Replay the same decisions during review.
- Advance the common cursor once with the checked publication. A finding may also drive learned values or another step. Retrying it would award them twice. A fresh finding or a standing condition can qualify a later step.
- For rejection alone, validate development against the original revision identified by the exact inspected branch and the bounded reconciliation ancestry. Keep the independent live-input checks for acceptance. Preserve completion, companion and final ref checks.
- Load the procedure from the reclaimed store with the resolved profile before publishing the replacement session.

## Operational surface

The existing terminal review and procedure controls remain local. Use the packaged owner, temporary memory and a synthetic provider for verification. No new listeners or credentials.

## Integration contract

Private memory protocol 2.43 adds a read-only operation at the checked open candidate. The owner derives the base and reads only the selected scope and mode's development record and the selected session cursor. It accepts no arbitrary key or historical revision. The result uses the existing state-row representation. Older owners cannot serve this contract.

## Risks / Trade-offs

A stale candidate can contain a forged earlier value or cursor. Compare both, including absent and unchanged evidence, and keep the bounded ancestry, receipt and head checks. Disclose only fixed refusal reasons. Scratch work is limited to declared effect steps and existing roster bounds.
