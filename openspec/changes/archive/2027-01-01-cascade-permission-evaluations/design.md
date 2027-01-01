# Design

## Context

The existing manual job builds one ignored connector test without keys and gives each provider its own step. Request builders, filters and scoring live in Rust. The workflow has no access to a maintainer's local model or invoice.

## Goals / Non-Goals

Keep orchestration small, bound costs before paying, and let a maintainer reproduce decisions from the revision and selected inputs. No general prompt or endpoint inputs, persistent database, judge service or automatic promotion. Interactive code and harness evaluations stay independent.

## Decisions

1. Use a typed plan and one runner. A secret-free step validates every possible request shape and reserves a worst-case total. Repeated service and checkpoint steps use workflow aliases. A single process holding every credential would simplify the loop but expose unrelated keys to each client. Separate jobs would need additional builds or reusable credential-bearing artifacts.
2. Each new band only measures surviving prompts on its own eligible actions. Rotate prompt order within cases for synchronous services and bind asynchronous results to opaque coordinates. Keeping multiple actions in one synthetic question could change the evidence and confound results. Retain production scope questions in their single call.
3. Send low-effort Haiku requests through Message Batches. A second batch is reserved only for the explicit uncertainty path at the next supported effort. Separate batch turnaround from synchronous latency. A blanket increase in first-pass effort would measure a different configuration.
4. Exchange only fixed choices through the runner's temporary directory between steps. Check correspondence and completeness before scoring. The secret-free checkpoint selects one common set of survivors, including no survivors when a gate fails. Diagnostic case identifiers are limited to the inner bands. Persisting per-case reports as workflow artifacts would make it too easy to use confirmation data for prompt edits.
5. Retain the historical transport comparison explicitly. Keep the existing dispatch cheap, add only exact reviewed main invocations for inner optimization and frozen comparison. A blanket workflow rule could authorize releases or arbitrary branches.

## Risks / Trade-offs

- [Model noise] → Compare matched cases, retain separate service counts, require independent confirmation and keep main unchanged when evidence is weak.
- [Timeout or unknown outcome] → Fail closed, never replay a submission and keep its reservation until accounted for.
- [Public corpus] → Separate family authors from prompt drafting and report outer bands only in aggregate. Replenish any group used for tuning.
- [Fresh runner] → A new dispatch starts with fresh controls. Only completed bands within a single run are reused.

## Operational surface

The manual job runs on an ephemeral Ubuntu x86_64 GitHub runner at the main dispatch SHA, without a container or listening port. Build once with the pinned mise action and Rust toolchain. Expose only KURU_EVAL_OPENAI_API_KEY, KURU_EVAL_TYPESAFE_API_KEY or KURU_EVAL_ANTHROPIC_API_KEY to the corresponding service step. The checkpointer has none. Use bounded HTTP requests on one origin at a time with redirects and automatic retries disabled. Preserve the single active workflow group and fresh-attempt restriction.

## Integration contract

Use the connector's existing closed models and JSON builders. Send one proposal to /v1/decisions or /v1/systemone and validate named answers with the production decoder. Map each /v1/messages/batches result to one expected opaque ID and validate model, stop reason, content and usage, independent of order. The runner builds polling and results paths under the original origin. Missing, duplicate, out-of-plan or malformed records cannot silently turn into permissions. Only the checkpoint writes advancement state from typed inputs.
