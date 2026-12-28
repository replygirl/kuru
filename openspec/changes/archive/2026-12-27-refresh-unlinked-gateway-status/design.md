# Design

## Context

The receiver replaces a live report without waiting for a status reader. The reader holds a movable handle so publication can proceed. The [earlier filesystem design](../2026-10-04-endpoint-record-replaced-name/design.md) describes what happens if a replacement arrives during strict admission. On Windows a delete-pending predecessor with zero links still has an inspectable handle. Strict inspection denies it. The same denial also covers objects still linked during deletion and invalid sizes.

## Decisions

- Keep strict inspection denied. Attach a distinct error source only to the regular, zero-link, nonnegative-size case. No decision depends on matching error text.
- Consume that evidence in the gateway's existing single status refresh, which drops the failed handle and bytes. The new read must still pass private directory, regular file, link, size, parsing, identity and receiver checks. A second displacement fails.
- Preserve strict behavior for service endpoints, credentials, pairing records, receipts and all writes. Classifying every unlinked denial as globally absent would change those readers' recovery choices.

## Risks / Trade-offs

The CI command diagnostic lacked a verb. The publication regression therefore controls the precise timing independently. Fixture diagnostics can name the verb but must never display the pairing code, token input or complete argument list.

## Operational surface

The existing local `kuru gateway status` command shares the receiver's private status directory on Windows x64 and Arm64. There is no listener, service registration, credential requirement or extra process for a refresh. The command line and output format are unchanged.
