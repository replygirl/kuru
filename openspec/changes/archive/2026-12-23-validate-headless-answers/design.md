# Design

## Context

Headless Run composes input before activating configuration. Its turn journal already distinguishes image-bearing requests, completed attempts and potentially dispatched work. A watch snapshot is replaceable and terminal stream text may be shortened.

## Goals / Non-Goals

Keep validation local to explicit Run. Preserve deterministic tool admission and public transcript ownership. Interactive, attached and worker requests do not accept this flag. Existing adapter additions are separate work.

## Decisions

- Read a regular file up to 64 KiB and compile once with the pinned offline validator. Reject external references and use bounded patterns. A generic schema URL loader would add I/O before trust.
- Carry one shared check through local admission and bind the journal to a content digest. A pathname could be replaced and two identical files should give identical results.
- Constrain requests capable of answering. Use the connector's strict subset when it applies and an explicit JSON instruction otherwise. Checking locally also covers incompatible routes and model refusals.
- Let the same actor correct at most twice before settlement. Preserve ordinary charging, cancellation and permission checks. Avoid replay by issuing answer-only corrections without reissuing tool requests.
- Classify the full settled text, using the existing outcome to identify missing text. Re-evaluate a completed journal locally for delivery. A stream snapshot would discard evidence. Do not treat a mismatch as an interrupted turn.

## Operational surface

Run accepts an explicit schema path and uses the same streams, credentials and native installation. No new listeners, settings or external services. The caller chooses the file and authorizes its contents for the answering provider.

## Integration contract

The Responses connector owns strict text format projection and local eligibility. HTTP fixtures inspect actual JSON request fields. Ineligible schemas go to speaking instructions and the original JSON Schema governs local acceptance in either case. Journal lookup retains the existing turn ID and verifies the separate input digest.

## Risks / Trade-offs

- Expensive schemas → bound size and complexity before dispatch and reject unsupported external resolution.
- User content in diagnostics → emit fixed reason categories. Keep the stream's existing public-only projection.
- New dependency weight → reuse the pinned validator with default retrieval features off and check packaged size in CI.
