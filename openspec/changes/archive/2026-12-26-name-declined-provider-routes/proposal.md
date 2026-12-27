# Proposal

## Why

After a person declines a fallback in the terminal, the error identifies the
participant with a UUID even when the sidebar shows an unambiguous name.
Windows job 160868901465 showed the UUID occupying most of the line, wrapping
“sharing declined” across the Activity panel and losing the match for the
completed frame. The person also has no way to match that ID to a sidebar entry.

## What Changes

- Identify the participant in route refusals using the same resolved display
  name as the model picker. Keep the ID fallback when there is no unique name.
- Verify both a named assignment and a declined fallback in a real terminal.
  Preserve selection by ID, the recipient approval check and the call counts.

## Capabilities

### Modified Capabilities

## Impact

Runtime provider refusal messages and the existing provider terminal tests.
No change to provider requests, SDK interfaces, account data or persisted state.

## Surfaces

- [x] interactive — completed frames after provider sharing review
- [ ] deploy
- [ ] integration
- [ ] agent-behavior
