# Design

## Context

The evaluator already issues bounded tool previews and a one-shot reply tied to the invocation. Workspace review supplies a separate complete display and persistence condition. A protocol client must never reconstruct, change or authorize either scope.

## Goals / Non-Goals

Carry existing review requests over the private session connection, preserve denial and existing authority decisions, and allow a one-request delegate. The host does not infer that a person is present or persist client identities. Session management and terminal attachment are separate changes.

## Decisions

Use an explicit launch selection for the original connection, and a declared display capacity on each connection. Keep tool and instruction channels separate. Verify delivery size before offering any question. Allocate an opaque request ID, retain the original reply and reserve bounded delivery capacity for both the question and its close. The host may delegate only an open tool request to a single connected surface. Recheck the eligible identities and choices under the state lock when answering. When the last reviewer departs, release the unanswered sender so the existing evaluator returns its own required outcome.

## Risks / Trade-offs

- A stale client or answer could grant a later request. Match the question and connection, consume the original reply once and release stale questions on settlement.
- A partial display could conceal the scope. Use the evaluator's safe projection and decline the entire offer when it cannot be shown in full.
- A stalled reader could block other clients. Reserve finite private delivery slots and apply the existing output deadline.

## Operational surface

The original host accepts optional local review flags. The authenticated Unix socket and Windows named pipe, client cap and frame limit remain unchanged. There is no listener, secret or new dependency to configure.

## Integration contract

The hello response describes effective review choices. Private review and close notifications are independent of the public event cursor. A submitted answer identifies a request and a permitted choice. Workspace trust and ordinary permission grants remain separate. A relay can answer only an explicitly delegated active tool request.
