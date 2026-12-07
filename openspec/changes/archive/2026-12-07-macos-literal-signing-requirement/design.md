# Design

## Context

The failed release passed ordinary signature integrity verification and notarization. Its explicit publisher requirement failed before codesign could evaluate the certificate.

## Decisions

Use Apple's literal requirement argument syntax at the existing native command boundary.

## Integration contract

The argument following `-R` begins with `=` and contains the complete requirement. The validated Team ID and both certificate OID checks remain part of that requirement. Native stderr supplies the cause when verification fails.

## Risks / Trade-offs

An ad hoc signature must still fail the publisher check. Verifying an independent Developer ID binary also exercises the acceptance path without using the release private key.
