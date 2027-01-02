# Measure terminal referrals without accepting partial verdicts

## Why

[The second comparison](https://github.com/replygirl/kuru/actions/runs/53223719400/job/164820245611) stopped on the generic "incomplete or unexpected batch result" error. The old diagnostic cannot say whether the service returned the wrong model, role or message kind, a refusal or a token limit. The staged evaluator also stops on fully accounted terminal responses for which the live reviewer asks the user.

## What Changes

- Preserve strict matching, identity, shape, metering and historical replay. Give failures specific closed diagnostics without provider text.
- On a successful, validated and metered staged call stopped by a refusal or a token limit, discard all answer text, record the cause and charge the call. Use Kuru's human fallback. Never interpret partial text or trigger another pass from it.
- Report the difference between a reviewer choosing ASK and a service ending without a usable verdict. Document how to check for fallback-driven gains.

## Capabilities

### Modified Capabilities

## Impact

The test-only Messages batch decoder, opt-in staged scores and contributor guide change. No application behavior, API submissions, live prompts, effort, scoring thresholds, secrets or workflow permissions change.

## Surfaces

- [ ] interactive — unchanged
- [ ] deploy — unchanged
- [x] integration — Anthropic Message Batches response validation
- [ ] agent-behavior — unchanged
