# Design

## Context

A receiver reports each state by replacing a private regular file. The status
command can still hold the preceding file when it checks the name. On Windows
a pinned file can also prevent the report itself.

## Goals / Non-Goals

Read a verified state even across a publication. Leave lock ownership and the
read policy for credentials, access and deliveries unchanged.

## Decisions

Keep the original pinned directory and open a checked movable handle for
reading live reports. Reuse the private record checks. When a report is absent
or a verified replacement displaced it, discard those bytes and read the name
once more. A blanket retry on permission errors could conceal unsafe changes.
An extra lock would introduce contention on the receiver's progress path.

## Risks / Trade-offs

A second displacement may still fail the command. This bounds inspection work
and preserves the final receiver lock check. Separate channels can report
different instants, as before.

## Operational surface

The local `gateway status` CLI reads the same private directory on all supported
platforms. No new network connection, credential, version or service is needed.
