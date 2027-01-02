# Batch reviewer outcomes

## Context

The Messages stream rejects a refusal or limit stop before interpreting any verdict. Kuru then asks the human with the review marked unavailable. The test-only batch transport previously conflated those terminal service outcomes with a wrong identity or an incomplete envelope. Nothing in the original failed log identifies which condition occurred.

## Decisions

Match every required response, validate billing and preserve the existing control. In staged comparisons, discard content on recognized non-answer stops just as production does. Count these referrals separately by cause and candidate. No partial verdict may authorize or deny an action, count as UNCERTAIN or earn another paid pass. Preserve the stricter historical experiment, which requires an actual label in every row.

## Risks / Trade-offs

A referral can coincide with the answer key's ASK. Review unavailability alongside exact scores and reject any apparent improvement that relies on it before nominating a prompt. Missing or duplicate members, unexpected models, unknown reasons, invalid blocks and usage failures still stop the comparison. Never include provider content in errors.

## Integration contract

The connector still uses the pinned [Message Batches API](https://platform.claude.com/docs/en/build-with-claude/batch-processing). Each JSONL row must have the expected custom ID, a successful result and the requested assistant message. Anthropic distinguishes [stop reasons](https://platform.claude.com/docs/en/build-with-claude/handling-stop-reasons) on successful calls from failed requests. Only end_turn can provide a verdict. Refusal, output exhaustion and context exhaustion can provide a metered human referral on staged runs. Use a loopback server to exercise both passes with these outcomes.
