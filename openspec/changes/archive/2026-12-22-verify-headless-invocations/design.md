# Design

## Context

Windows permits a break event to target a process group created for a
specific child. The existing owned process API retains the original handle
and requires that group. A Ctrl+C-only subscription misses a targeted break.
The Unix-only pipe helper and Windows argument-only fixture exercise
different portions of the same script interface.

## Goals / Non-Goals

Use one set of externally observable expectations across native systems.
Keep the existing session journal, status meanings and output protocol.

## Decisions

- Keep the subscription from before stdin through settlement. Reuse Tokio's
  native Windows event streams as the server already does. Broadcasting a
  console-wide signal would reach unrelated processes.
- Drive real pipes with the platform's owned children. Keep Unix-specific
  terminal and held-output checks where they exercise OS-specific behavior.
  Share provider and output assertions so retry cases also exercise the
  transport matrix without duplicating costly fresh turns.
- Inspect provider counts and replace a prior effect with a local marker
  before retry. The same final file contents alone would miss a second write.
- Reproduced before modifying the CLI on `73ae59c7`: conflicting global
  selectors separated by `run` created memory and exited 1. Whitespace-only
  sources together created memory and exited 0 because the inserted label
  counted as input. Check the merged selectors before dispatch and the two
  sources before adding the literal-data label.

- The first request-count check observed contacts rising from 11 to 12
  on reuse and 13 to 14 on refusal because `select_model` consulted the
  provider catalog. Read the existing journal under the already selected
  driver before discovery for explicit IDs. Use one shared identity,
  output and possible-dispatch check for normal and early admission.
  Preserve local provider authentication, trust, permissions, ordinary
  session validation, cancellation, delivery and owned cleanup. An
  unresolved but safely resumable or absent turn still receives all
  ordinary model and turn setup. A reused result never requests an
  exit dream. Check locally configured credential presence and subscription
  session identity inside the connector without making a refresh request.
  Keep routes without a configured key usable.

- Public-turn storage enforces nonblank text without control characters,
  with a 128-byte UTF-8 maximum. Prior headless checks allowed 256 bytes.
  A 129-byte ID reached malformed configuration before validation. Share the
  public-turn check between startup and storage. Pre-v7 state journals were
  keyed by a digest and could hold longer IDs. Retain exact completed
  journal reads in the runtime, reject non-storable IDs for dispatch and
  never silently shorten or rewrite them.

## Risks / Trade-offs

- [Blocked stdin, stdout or provider] → Drain pipes concurrently with bounds.
  Hold a follow-up at the loopback endpoint, await actual dispatch and clean
  up via the retained owner on failure.
- [State leaking across cases] → Use disposable project and data roots, fake
  credentials and explicit session selection. Carry the coverage destination
  into instrumented child processes.

## Operational surface

Tests launch the existing Kuru binary in isolated local sandboxes using
the prepared memory supervisor. No live provider, release or extra program
is required. The Windows signal targets only the owned process group.

## Integration contract

A private HTTP listener on an ephemeral loopback port supplies model
metadata and a controlled speaking response with one file tool. Observe
the complete composed prompt, stdout format, exact process status, bounded
stderr, private sentinel exclusion and the tool result independently.
A script can only resume a completed request with matching identity.
