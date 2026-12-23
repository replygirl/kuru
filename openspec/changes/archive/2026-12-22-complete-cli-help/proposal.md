# Proposal

## Why

Several nested commands and arguments leave the caller guessing about input formats, defaults and consequences. The existing manual and shell completions inherit gaps in the command metadata, so correcting just a documentation page would leave the same gaps in an installed binary.

## What Changes

Give every visible command and argument meaningful help in the CLI definition. Expose finite choices and mode roles through that definition, explain open-ended inputs, add usable examples, check the generated outputs and update the command reference.

## Capabilities

### New Capabilities

### Modified Capabilities

- `shell-support` — consistent descriptive help, argument choices and examples across pure terminal, completion and manual output.

## Impact

Terminal CLI metadata, shell-support rendering and tests, and the public commands reference. No change to accepted inputs, command execution, release inventory or stored data. No new dependency is planned.

## Surfaces

- [x] interactive — terminal help, manual and shell completions
- [ ] deploy
- [ ] integration
- [ ] agent-behavior
