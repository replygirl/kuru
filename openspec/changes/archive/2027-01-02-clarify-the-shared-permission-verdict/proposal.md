# Clarify the shared permission verdict

## Why

The last screen caught a mistaken grant without losing correct approvals, but two unrecognized decisions stopped the most promising policy. Test whether stating how to choose a single verdict helps while respecting each transport’s existing response format.

## What Changes

- Compare shared decision wording locally in the opt-in permission trials.
- Exercise the selected text in `providers/review/trials/prompts.rs` against the control across the existing transport tests.

## Impact

Only test prompts in kuru-connectors change. Keep response parsing, control, cases, scope, effort, thresholds and selection fixed. No additional CI inference or nomination.
