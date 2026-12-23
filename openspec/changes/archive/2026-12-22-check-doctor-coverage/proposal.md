# Proposal

## Why

Doctor conditions already form a closed vocabulary, but numeric exit statuses are scattered between report construction, printing and the error path. A new result could miss the troubleshooting guide without a failing check.

## What Changes

Use an internal enum for all four existing status values and exercise the serialized condition and status sets against the checked guide. Keep every exit number, JSON field, message, precedence decision, observation and side effect unchanged.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

None.

## Impact

Only the doctor report and the CLI's extraction of its exit code in `apps/kuru-tui`. No new dependencies or changes to publication.

## Surfaces

- [x] interactive — preserve every CLI observation and message
- [ ] deploy — unchanged
- [ ] integration — unchanged JSON contract
- [ ] agent-behavior — unchanged
