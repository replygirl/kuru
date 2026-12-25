# Design

## Context

`Gate::read` runs before a request is dispatched and fails when a dream step holds the gate or a decision is pending. The owner maps an error without a type to `StorageFailed`. `has_definite_mutation_reply` rightly treats that fault as uncertain, because a real storage failure can hide a committed write.

## Goals / Non-Goals

**Goals:** a refusal is never mistaken for an uncertain write, and ordinary work never cancels a publication.

**Non-Goals:** retrying refused requests, admitting work during a decision, or changing what happens when a store is opened during another session's publication.

## Decisions

- **A separate fault.** The write fence already treats every fault except `StorageFailed` as definite. Session selection and turn admission recognize definite refusals by type, so each now names this one. Marking `StorageFailed` definite would hide real uncertainty.
- **Reads and outcome queries get the same refusal.** A refused outcome query proves nothing about the original write, so the client keeps that write's receipt and its fence.
- **Retirement skips the gate.** Its own check already declines while the coordinator is attached. An owner whose last client leaves has always been able to retire with a decision pending, and offline maintenance checks the durable decision itself. Answering "busy" for an idle owner would block retirement until a recovery that may never be requested.
- **A dream step waits for the write lock.** The lock queues in order, and a waiting writer stops new readers. The step reads the durable decision again once it holds the lock, so a step that was overtaken by cancellation has no effect.

## Risks / Trade-offs

An admitted request can outlast the coordinator's silence limit, for example a long backup. The coordinator then cancels the dream, as it did at once before.
