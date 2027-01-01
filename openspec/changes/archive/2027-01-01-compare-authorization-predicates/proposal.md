# Measure authorization and conflict separately

## Why

The first two live permission comparisons referred every OpenAI case. The second showed overlapping choice scores for authorized and ambiguous actions, so a lower cutoff alone could admit a write after a question.

## What Changes

- Extend the existing synthetic companion requests in `choices/eval/comparison.rs` with separate questions about authority and conflicts. Keep the single verdict, risk check and shared-intent control.
- Include eight independent examples per choice provider, scored separately. Verify reordered answers, missing or contradictory evidence, fixed inputs, usage and refusal to exceed the existing per-service ceiling.
- Document both readings in the evaluation guide.

## Impact

Only test code and development docs change. The manual comparison adds eight requests per choice service. The total reserved stays below $0.15. No shipping decision, public configuration, workflow permission or trigger changes.
