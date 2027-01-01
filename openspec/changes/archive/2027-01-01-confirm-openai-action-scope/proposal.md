# Resolve clearly authorized actions on the OpenAI API route

## Why

On three runs of the shared 24-action comparison, the single OpenAI choice referred every action to a person. A lower choice cutoff would also have approved ambiguous actions. In run 53176729002 independent questions distinguished a requested count and an exact edit, but using them alone to refuse actions incorrectly blocked two cases needing clarification.

## What Changes

- For an eligible OpenAI Decisions file write, patch or foreground shell command, ask for the verdict, authorization, conflict and risk in the same request. Use the tested strong authorization thresholds with an affirmative majority choice. Require the existing strong deny threshold and corroboration for a refusal.
- Reject missing, extra, malformed or inconsistent answers. Leave the one-question path for other operations and Jev, existing hard rules, session shell consent, recipient and request count unchanged.
- Preserve the single-verdict comparison and score the actual decision separately against the same synthetic cases. Exercise extra ambiguous and conflicting inputs within the existing service spending ceiling.

## Capabilities

### Modified Capabilities

None. The automatic-permission-review specification already requires one bounded request and human fallback.

## Impact

The connector's native decision client, its tests, synthetic evaluations, architecture, configuration and contributor docs. No credentials, tools, actor histories, endpoints, CI triggers or new dependencies.

## Surfaces

- [ ] interactive
- [ ] deploy
- [x] integration — OpenAI Decisions answers for several questions on one action
- [x] agent-behavior — when a reviewer resolves an eligible one-time request
