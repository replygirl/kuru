# Design

## Context

The failing process is the application running a tool on a Tokio worker. Changing the parent test or dispatch thread cannot address that worker. A nested dispatch can have several live poll frames, including temporary moves into a tracing wrapper. The total is platform- and profile-dependent.

## Decisions

Use narrow allocation boundaries at dispatch where large nested futures would otherwise be moved into the caller and instrumentation. Continue polling them inline in the same task. Use the existing streaming PTY case and state report reconciliation tests to exercise the live path on ordinary stacks.

## Operational surface

Use the pinned native builds on the existing Linux, macOS and Windows runners.
The terminal fixture binds one ephemeral IPv4 loopback server with fake keys,
isolated storage and the normal worker limit. It uses no hosted account or
container. The application gains no listener or configuration setting.

## Risks / Trade-offs

A small, short-lived allocation on a tool call is preferable to increasing the size of every executor thread or spawning an independently cancellable task. Check how much state is retained in the path and preserve the current no-tool path.
