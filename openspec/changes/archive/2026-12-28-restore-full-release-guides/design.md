# Design

## Context

The six product guides total 217,651 bytes on the current release branch. Supplying introductions fits the previous budget but removes first-hand evidence about shipped behavior.

## Goals / Non-Goals

Make the full selected sources available in the first request. Keep the publication contract and approved sources unchanged.

## Decisions

Use 512 KiB for the combined context string. This allows more than twice the current content and preserves a predictable upper bound. Append committed page bodies as a whole through the existing byte check. Keep the separate output budget. Omit the model, provider and URL overrides so the pinned client uses its default Claude model and the native Anthropic Messages API. The release step maps the same scoped secret to `ANTHROPIC_API_KEY`. Remove the old compatibility adapter workaround once the client replays a signed thinking block and tool result in the same conversation.

## Risks / Trade-offs

More input increases request size and can increase cost. This bound covers Kuru's context string. Communiqué supplies history and tool results separately. Exceeding the bound still fails visibly before generation. The 1.12.0 default, Claude Opus 5.6, requires 30-day retention unless the organization qualifies for a zero-retention exception. Review the default on future upgrades.

## Operational surface

The same hosted Ubuntu notes job runs Communiqué 1.12.0 with its existing scoped key. No service, secret or runtime topology changes.

## Integration contract

Continue passing TOML context for the exact checkout to the pinned tool. Use a local compatible endpoint and synthetic key to check the initial request directly, including content after the first heading of each guide and the model sent on the wire. Check the native request path, authentication, thinking signature, tool invocation and tool result on the second turn. Verify URLs, digests and provenance for all five locked archives.
