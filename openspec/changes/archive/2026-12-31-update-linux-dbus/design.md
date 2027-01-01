# Design

## Context

Kuru pins the client shared by the two Linux credential paths. The package-wide scan correctly flags the older release even though the advisory describes a service-side failure.

## Decisions

Stay on the same major and upgrade the common workspace pin. A scan exclusion could hide vulnerable consumers, and separate pins could retain an affected copy in the graph.

## Integration contract

The Linux platform boundary continues to own the Secret Service client. Retain the existing runtime and proxy features, native identifiers, private data formats and synthetic tests. Verify the adapter and direct client resolve together on both supported Linux architectures.

## Risks / Trade-offs

A dependency resolution can change unrelated platforms. Review the precise diff and keep native Linux CI coverage.
