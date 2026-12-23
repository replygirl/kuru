# Design

## Context

The service previously treated its canonical start directory, endpoint identity
and lease digest as interchangeable. The resolver and session catalog now
represent those decisions explicitly.

## Goals / Non-Goals

Keep one process owner per project and preserve existing storage and driver
safety rules. This stage does not change terminal selection or the policy for
previously independent worktree stores.

## Decisions

- Pass the actual canonical workspace into the child. Sending only a projected
  path would lose proof when a corresponding directory is absent.
- Use the checked existing projection prefix for process startup. Making the
  worktree its working directory can prevent removal while another client lives.
- Compare projected bytes and the native scope digest at admission. A digest
  alone would remove the path check. Never derive a launch root from those bytes.
- Retain the driver's workspace separately from its replaceable exchange
  connection. A stale link must fail before a replacement selection can take
  authority from a live claim.

## Integration contract

Keep the existing service handshake, driver generation, operation receipts
and owner lifetimes. Derive the path used by the authenticated endpoint from
the same project proof that supplies the lock digest and image provenance.
Keep historical revision namespaces and explicit restore remaps intact.

## Risks / Trade-offs

- [Lost or swapped link] → Check retained directory identities and the two
  current records before selection and publication.
- [Unrelated store available at the checkout] → Refuse a mismatched ordinary
  scope before owner election. Provide separate administration in a later change.
- [Cross-platform process lifetime] → Use the shared process primitives and
  exercise the real child owner with a bounded fixture.
