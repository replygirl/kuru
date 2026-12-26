# Design

## Context

Raw operating-system strings can be nonempty even when conversion to Unicode or the provider's trimmed presence test fails. This makes a binary presence check unreliable.

## Decisions

Use the same connector-backed local predicate for each selected key after review. Discard key contents inside the connector. A rejected value remains an unavailable key in each display. Keep existing header checks and avoid treating presence as proof of remote access.

## Operational surface

The existing local executable inspects one authorized selection. It adds no bind address, network connection, platform dependency, credential store operation or new secret. The optional online catalog still skips unavailable keys.

## Risks / Trade-offs

Keep unapproved and keyless connections separate from missing keys. A selected primary key can be locally present even if a remote service would reject it.
