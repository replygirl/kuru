# Design

## Context

One action may have several independent risk factors. A single verdict uses less input, while independent questions can expose conflicts. Native read dispatch already checks approval before joining a parallel wave.

## Goals / Non-Goals

Compare alternatives on the same data before changing interactive defaults. Avoid production timers for batch formation or cross-actor prompt sharing.

## Decisions

- Reuse the fixed corpus, request builders and scoring under test-only boundaries. Copying live prompts into fixtures could leak private state.
- Compare a single verdict with an independent risk check and a group of same-intent actions. Mixed intents could leak evidence or distort authority. Measure the native read path separately so free policy decisions stay on the fast path.
- Reserve a conservative cost for bounded text requests and outputs before sending. Treat failure as spent. Counting only successful responses would lose ambiguous transmissions.
- Keep paid checks manually dispatched on main. Prepare the selected test executable before exposing any credential. Automatic PR checks would give untrusted changes access to secrets and spend.

## Integration contract

Use the official OpenAI Decisions and TypeSafe System One endpoints and the Anthropic Message Batches endpoint with synthetic text only. Bind typed answers by name, never by arrival order. Validate counts, probabilities and usage and reject missing, duplicate or unknown results. Keep one submission per planned request. Poll the fixed batch origin for completion. Emit typed metrics only.

## Operational surface

Run a native Linux test binary on the hosted Ubuntu runner with the pinned Rust toolchain. It opens no listener and contacts each selected service by HTTPS, bounding concurrent requests. Only the selected KURU_EVAL_OPENAI_API_KEY, KURU_EVAL_TYPESAFE_API_KEY or KURU_EVAL_ANTHROPIC_API_KEY is required for an individual comparison.

The workflow runs with read-only repository access, a main branch guard and no release or deployment hooks. Separate evaluation keys stay in the step that executes the already built test. A new manual dispatch is a new spend decision.

## Risks / Trade-offs

- Low sample size → label results as calibration and retain counts and model identity.
- Unexpected tier, service or parsing failure → stop that comparison and preserve the reservation. Never print arbitrary response text.
- Long queue → bound poll time and distinguish batch completion time from interactive latency.
