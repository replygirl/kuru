# Design

## Context

Election, shutdown and maintenance share native locks. An inspection
briefly takes the start lock before probing an owner. A cancellation keeps
its old transport until a replacement completes authentication. Large
operation frames have a byte cap and share a separate memory permit.

## Goals / Non-Goals

Use existing evidence of progress, diagnostics and lock order. Keep the
wire format, protocol version, client replacement, identity checks and
post-dispatch receipt handling. SQL and backup progress belong to the
operations producing them.

## Decisions

- Renew once after gaining election and once after accepted retirement
  where applicable. Letting each temporary inspection probe refresh a
  wait could leave a stalled owner alive forever. Do not attribute the
  activity record of a competing starter to this command.
- Observe completed byte transfers on authenticated operations. Raising
  a total timeout would still interrupt a progressing large request.
  Require a complete compact proof during each handshake step. Counting
  arbitrary untrusted prefixes could extend a replacement beyond the
  abandoned connection's protection interval.
- Preserve the existing single frame allocation behind the length check
  and permit acquisition. A new chunked wire protocol would add framing
  and correlation state without improving those bounds.

## Risks / Trade-offs

- A slow client can occupy its admitted frame longer → keep the byte cap,
  attachment count and shared permit, and stop on stalled reads or writes.
- A retirement reply is lost → only actual checked authority permits work.
  Never infer retirement from a disconnected or silent endpoint.
- A command starts behind a different starter → keep the initial election
  wait bounded and refuse to use another command's unverified progress.

## Operational surface

The same local socket or pipe carries the same bounded JSON frames. A
partial operation is discarded on transport loss. Shutdown and inspection
retain their normal authority checks and cannot displace an active owner.

## Integration contract

Untrusted handshake frames, authenticated operation frames and waiting
for a new operation on an idle presence connection remain distinct. Only
complete decoded requests dispatch. Call and generation checks, ordinary
reply errors and uncertain writes keep their existing meanings.
