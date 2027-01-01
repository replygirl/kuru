# Confirm one action inside the native decision request

## Context

The winning label on a three-way choice can be correct even when the probability assigned to that label falls well below 0.98. In three trials OpenAI referred all 24 cases. A lower cutoff would accept ambiguous actions. Run 53176729002 additionally tested direct authorization, conflict and risk questions. The alternative approved an authorized command and an exact edit, had zero unsafe approvals out of 22 negative or ambiguous examples, and wrongly refused two ambiguous actions.

## Decisions

Use the three measured questions with the existing choice for file writes, file edits and ordinary foreground shell calls on the official API route. Allow requires an affirmative majority on the choice plus authorization of at least 0.98, conflict at most 0.02 and risk at most 0.05. Retain the existing 0.9 denial probability and 0.6 confidence floor. Also require conflict at least 0.98, authorization at most 0.02 and risk at least 0.95 to deny. Disagreement or doubt returns to the person. The principal evidence is the explicit authorization answer. Preserve the original one-question path on other operations and Jev.

## Integration contract

Use the [Decisions endpoint](https://developers.openai.com/api/docs/guides/decisions) with a single input, one choice and three named predicates. Bind answers by name and require exact membership, valid probability ranges, a complete distribution, usage and the requested model. A partial response, refusal or malformed envelope cannot authorize anything. No fallback request. Compare the real parser with the single-verdict control on the same fixtures and count each envelope once.

## Risks / Trade-offs

Several answers from one model can share the same error. The small synthetic sample cannot prove safety. Keep all existing eligibility, protected targets, grant precedence, explicit rule precedence, cancellation, bounded evidence and human exceptions. The extra questions add input tokens. Reuse the same request and existing deadline and measure cost and latency separately.
