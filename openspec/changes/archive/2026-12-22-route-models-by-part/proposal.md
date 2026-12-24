# Proposal

## Why

One project-wide selection makes it hard to balance response speed and model
capability across parts. A person choosing a model for a particular part
needs to know which model actually ran, how much work it did and what a
refusal means. Saved choices must follow identity across membership changes.

## What Changes

- Add validated Codex choices by mode and part, with configured selectors,
  stable remembered IDs and mode declarations. Keep the four built-ins
  neutral. Apply managed constraints to every new selection.
- Resolve one model and effort per actor request. Use that selection for
  inference, context, output limits, compaction, pricing and cache routing.
  Report catalog conflicts and named failures without changing providers.
- Retain optional effort and provider-attempt time in the existing immutable
  usage ledger. Fold session and actor totals from the same records, including
  archived actors, interrupted calls, dreams and compaction.
- Extend `/model`, `/effort` and their pickers for a specific part. Show
  effective choices and sources, clear remembered overrides, and add the
  breakdown below the session totals in `/cost`.

## Capabilities

### New Capabilities
None.

### Modified Capabilities
- `configuration-schema` — part selectors, saved precedence and managed locks.
- `mode-policy-contract` — pure, provider-specific per-part declarations.
- `context-usage-accounting` — selected model facts, duration and actor fold.
- `project-memory-service` — private protocol and comparable settlement evidence.
- `chat-harness` — commands, pickers, diagnostics and part-level reporting.

## Impact

`kuru-core` owns the validated data and schema. `kuru-runtime` resolves
requests before actor dispatch and measures attempts. `kuru-memory` stores
and groups invocation facts on the operational branch. The private service
wire advances so incompatible attachments fail closed. Earlier ledger rows
remain readable. `apps/kuru-tui` exposes these choices and reports through
the existing terminal. Update user and contributor documentation. No new
provider, credential source, public command, dependency, background task or
SQL table.

## Surfaces

- [x] interactive — existing terminal pickers, commands, reports and warnings
- [ ] deploy — no release or deployment change
- [x] integration — configuration schema, provider requests and private wire
- [x] agent-behavior — deterministic model and effort selection for each actor
