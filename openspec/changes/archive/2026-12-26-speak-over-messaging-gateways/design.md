# Design

## Context

The foreground receiver can resolve an address, disclose the audience, check a binding and hand text to the session driver. It has a separate loop for the one pending typed tool decision. Installed English recognition and two local voices share one PCM format.

## Goals / Non-Goals

**Goals** include bounded memory, responsive shutdown and an unambiguous distinction between conversation and approval.

**Non-Goals** include a microphone, automatic remote transcription, a saved preference, new control events and a separate journal for audio.

## Decisions

1. Keep a run-scoped choice on the gateway command. A workspace setting would let a checkout enable downloads or speech without the operator's intent.
2. Prepare a transcript where an image would be prepared, after routing and before ordinary dispatch. Passing transcripts back into command parsing could turn untrusted media into control authority.
3. Project the public speaker to a number. Reading an internal ID or a private part label would disclose unnecessary information. Send text first so optional audio cannot postpone the readable response.
4. Keep processing on a blocking worker with the receiver's stop token. Wait for the worker to finish before releasing the receiver. A detached task would let speech outlive the authorization being checked.

## Operational surface

Use the existing foreground gateway on supported native builds. Keep the normal bot credential, deployment and polling limits. The installed model and synthesis engine run locally without a device, additional secret or network listener. Explain the selection at launch and to the conversation.

## Integration contract

The authenticated attachment supplies a bounded byte source and media hint. The connector handles decoding, local recognition and complete WAV generation. The messaging adapter owns delivery outcomes and destination encoding. Local tests drive a loopback bot, the real executable and a scripted provider, without touching a real account.

## Risks / Trade-offs

- Recognition can be wrong. Offer typed recovery and never interpret speech as a review command.
- A revocation can race synthesis. Recheck before upload and avoid retries on ambiguous outcomes.
- Long replies can exceed the media bound. Preserve text and omit audio without clipping.
