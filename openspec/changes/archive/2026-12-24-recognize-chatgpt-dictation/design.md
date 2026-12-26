# Design

## Context

The local recognizer accepts signed 16-bit mono PCM. Kuru already owns the checked ChatGPT session. OpenAI's [dictation client](https://github.com/openai/codex/blob/main/codex-rs/backend-client/src/client.rs) submits a multipart file under the ChatGPT backend and reads a small JSON response.

## Goals / Non-Goals

**Goals:** Bind a clip to one approved login. Accept only valid speech input and return text or a fixed diagnostic. Keep the network operation cancellable and bounded.

**Non-Goals:** No API key option, provider selection, speech model prompts, new chat block, playback, device access or automatic fallback.

## Decisions

- Hold the active subscription read guard and compare its existing opaque binding to the one selected before capture. A pending sign-in has no transcription API.
- Send one WAV payload to the fixed sibling of the Codex route. Keep the multipart body replayable for the existing bounded subscription recovery policy. Use no user-supplied endpoint.
- Bound reply bytes and wait only for progress while reading. Validate the transcript before returning it. Dropping the future abandons the operation.

## Integration contract

The connector owns POST /backend-api/transcribe. The session accepts the existing opaque login binding and mono samples. It returns plain text from the JSON text field. A loopback fixture checks request bytes with synthetic credentials. No new persistent identifier or public control schema.

## Risks / Trade-offs

- A recording already received by a service cannot be recalled. The client must visibly select this route before capture.
- The subscription can lose speech entitlement. A fixed failure leaves the clip unsent elsewhere. Hosted availability requires later live verification with the user.
