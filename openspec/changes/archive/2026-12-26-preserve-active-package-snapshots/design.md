# Design

## Context

The private inventory is replaced atomically. Its file identity is shared by all packages. A running session already holds each approved package and its captured material.

## Decisions

Use the immutable approved text for active package content. Keep path and identity checks on ordinary files and verify package bytes at launch. Reserve the identity of inactive installed servers only for validating declarative rules. Keep them unavailable for execution. Describe actual server permission defaults before approval and expose omitted contributions without publishing private paths.

## Risks / Trade-offs

A disable or an update is visible on next launch. It cannot silently change the authority of an existing session. An unrecognized alias must still fail validation. Catalog limits prevent unbounded growth.

## Operational surface

Installation, inspection and launch use the existing command path. Local tests use isolated private directories, synthetic packages, hooks and loopback providers.
