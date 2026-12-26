# Design

## Context

Public conversation records and private actor history already carry typed images. Responses currently stringifies structured records and rejects every image. A native continuation keeps a previous input and exact output ranges per actor. Neither those ranges nor arbitrary JSON in tool output is an image source.

## Goals / Non-Goals

Provide one bounded pixel preparation path and native subscription encoder, preserving ordinary text behavior and provider separation. Defer attachment gestures, memory acceptance, file permission integration, clipboard access and language servers to their own increments. No network media resolution, inference-based image analysis during validation or credentials from another application.

## Decisions

- Pin the Rust image codec with only the four required formats. Bound source bytes, dimensions, decoded pixels and allocation before decode. Reject animation, apply orientation, fit within 2048 pixels on each side and create a lossless PNG from the visible pixels. Report source and final dimensions. Cap prepared data below the existing typed message size. Stage decoding on a blocking worker.
- Use an explicit user image block or an image beside a checked successful tool receipt. Other structured content and user-provided JSON stay text. Keep API-key and demo refusals. Positive model exclusion applies before dispatch. Missing metadata does not invent an incompatibility.
- Use a non-content measurement of the effective input. Keep the serialized payload and actor-local continuation intact and measure the text envelope without the data URLs. Use a documented local patch estimate for visual tokens. Check image count, complete wire bytes, ordinary text transport and reserved context independently.
- Review any additional registry dependents of the archive compression crates and preserve the existing release-input integrity checks.

## Risks / Trade-offs

- Repeated media across history can be expensive. Keep the non-image path lightweight and normal image output inside existing per-message limits. Enforce file and decode limits independently of provider limits.
- A pixel conversion can remove hidden metadata. Expose the resulting dimensions, disclose normalization and preserve alpha. A refusal uses stable reasons without original values.
- A catalog may not supply a capability. Treat the model as unsupported only on positive evidence. No fixed list of eligible names or remote counting call.

## Integration contract

Use OpenAI's [vision input](https://developers.openai.com/api/docs/guides/images-vision?api-mode=responses) and [function output](https://developers.openai.com/api/docs/guides/function-calling) contracts for image objects and data URLs. The subscription [model catalog](https://github.com/openai/codex/blob/main/codex-rs/protocol/src/openai_models.rs) can disclose input modalities. Verify with isolated native HTTP tests and synthetic credentials. No live sign-in or external dispatch.

## Operational surface

No new switch, permission, persistent format, clipboard access or user-facing tool in this increment. Use the existing provider and project checks. Native CI exercises codecs on supported targets.
