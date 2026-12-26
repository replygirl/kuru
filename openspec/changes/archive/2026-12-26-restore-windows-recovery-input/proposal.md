# Proposal

## Why

The Windows recovery prompt turns echo on for callers that had it disabled. In the #482 ConPTY job, the observer measured input mode 435 before a wrong-key refusal and 439 after it. The difference is the echo flag.

## What Changes

Capture native console modes before entering hidden input and restore the exact initial modes on normal completion, cancellation and errors. Keep recovery usable when standard output is redirected. Check both refusal and cancellation under the independent ConPTY observer.

## Capabilities

### Modified Capabilities

## Impact

The CLI memory reader, Windows console guard and existing ConPTY fixtures implement the current native terminal and sealed memory requirements. No new command, dependency, credential access or storage change.

## Surfaces

- [x] interactive — hidden memory recovery and first-use acknowledgment
- [ ] deploy
- [ ] integration
- [ ] agent-behavior
