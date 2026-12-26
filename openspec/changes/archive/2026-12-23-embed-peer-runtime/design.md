# Design

## Context

The application library owns launch review, permission persistence, nested prompts and per-project leases. The runtime owns a bounded, public session stream with private one-shot questions. The memory service starts the current executable with a reserved invocation.

## Goals / Non-Goals

Let a Rust application construct a conversation and request explicit reviews with the same budgets and authority as a local session. Keep history mutation, provider requests, speaker choice and raw harness internals private. External attachment, package installation and alternative providers are separate work.

## Decisions

- Put the facade in the existing application library. Reuse launch policy and session admission directly, without feeding a prompt to a command parser or opening a terminal. A new crate above the runtime alone would duplicate workspace checks and grant persistence.
- Give each prepared launch its exact manifest and retained directories. A host can decline or review that snapshot once. Never let a repository option turn on host review authority.
- Drive one local control client in process, without binding a listener. Route questions through the current evaluator. Preserve public event bounds and snapshot recovery. Avoid a second queue of cloned actor histories.
- Dispatch the two internal memory commands at host startup through one shared helper. Keep the driver alive through accepted work and close the session and memory on both success and failure.

## Integration contract

The application library exposes the Rust facade and the sample supplies its own event loop. A launch prepares one workspace manifest. Each host owns its active session, drives public events and resolves only its own outstanding requests with the stable IDs from the control layer. The host dispatches the native memory entrypoints before handling its own arguments. Fixtures run the standalone host with the same service, isolated project and provider doubles as the command line tests.

## Risks / Trade-offs

- Slow readers → keep bounded observations and surface a recoverable gap.
- Abandoned turns → close the client, await driver cleanup and document the explicit shutdown contract.
- Public API drift → expose only documented SDK types and versioned events. Document semantic versioning and require release notes for breaking changes.
