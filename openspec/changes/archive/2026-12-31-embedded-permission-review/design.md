# Design

## Context

The connector review deadline includes queuing, model loading and the
forward pass. Hosts without a GPU or third-party daemon must still run the
binary. Native filesystem checks and private directory handles already exist.

## Goals / Non-Goals

Keep startup independent of large assets and avoid any resident worker in
the common provider-backed path. No local agent, copied provider session,
application-wide worker service or model training is required.

## Decisions

- Use an embedded CPU inference library with an audited data-only model
  format. A separate server would change installation, lifecycle and
  privacy guarantees. Keep the choice independent of the active provider.
- Verify the complete data before decoding. Use private, revision-specific
  names so a partial update cannot replace a previous complete version.
  Reading a trusted filename alone would miss corruption.
- Reuse loaded weights briefly, isolate inference state and cap the
  submitted context. A prefix that loses part of the action could authorize
  a different request. Resource contention must preserve human fallback.
- Use an independent scope check before accepting an allow. The initial
  three tiny-model trials showed that prompt wording alone could change
  false approvals dramatically.

## Integration contract

The connector owns the fixed HTTPS download URLs and accepts only the
pinned GGUF and tokenizer bytes with known sizes and SHA-256 digests.
The model card and license are linked in the documentation. The download
uses no inference credentials or arbitrary repository URL. Redirects stay
within the expected model distribution hosts. A loopback fixture can supply
tiny substitute assets in tests. Use the same typed decision and usage
contract as the provider reviewers. The local model cannot request tools.

## Risks / Trade-offs

- Heavy model or cold CPU → measure first and subsequent requests, cap
  context, bound outstanding work and unload on idle.
- Native dependencies can increase release size and build requirements →
  prefer portable Rust, pin dependencies and verify the release build.
- Bad positives → require both independent checks, track false allows and
  unnecessary questions separately, and retain human control on uncertainty.
