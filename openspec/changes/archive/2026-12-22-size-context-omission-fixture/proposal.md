# Proposal

## Why

On Windows a mandatory demo request needed 3,922 tokens before the 256-token output reserve in the 4,000-token test window. This failed before the headless fixture could verify that an older message was omitted, and the fixture did not explicitly resume the original session.

## What Changes

- Resume the seeded session in `apps/kuru-tui/tests/cli.rs`, keep the whole old prompt larger than the configured window under the demo estimator and leave space for the current request.
- Assert successful JSON, the same session, absence of the omitted text from stdout and stderr, and its durable presence in export.

## Impact

One existing cross-platform CLI fixture. Production request sizing and budgets stay unchanged.
