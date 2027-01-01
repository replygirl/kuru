# Design

## Context

The app owns private grant publication and the terminal event loop. The runtime controls admission and the connector owns checked decisions. The harness mutex can stay held for a complete turn.

## Goals / Non-Goals

Keep the live mode switch independent of that mutex. Retain the existing permissions command and its exact grant view. Do not persist shell escalation authority or model-authored text.

## Decisions

- Open private settings against the retained workspace identity. Repository files could silently expand disclosure, and a single account-wide setting could leak guidance to another project. Validate and compare the last record under a private lock before publishing updates.
- Keep the review session next to the terminal. A settings change invalidates in-flight classification even during inference. Construct the recipient from the active harness when admitting a locally authored request. A per-message route switch would change the recipient mid-turn.
- Reuse the permissions inspector and remappable commands. A dedicated editor keeps guidance out of chat recall, transcript and history. Review outcomes use the existing bounded observations. The user explicitly selects review of unrestricted shell commands for the present session.

## Integration contract

The provider is an existing isolated reviewer. Jev is an explicit disclosure to TypeSafe with a separate environment key. The app never acquires another account's credentials. The ordinary approval receiver owns all human answers.

## Operational surface

The existing native Kuru terminal owns the controls on all supported architectures. There is no new listener, container, helper binary or required key. Provider selection uses existing authentication. Jev uses only TYPESAFE_API_KEY. Each review shares an eight-second deadline across at most two passes with no transport retries.

## Risks / Trade-offs

Simultaneous settings edits could overwrite a stricter choice. Reject stale publication and retain the safe mode. Unsupported recipients use the human path. Keep visible controls in both full and plain terminal layouts.
