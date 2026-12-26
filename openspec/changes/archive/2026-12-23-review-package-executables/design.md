# Design

## Context

The private inventory binds a reviewed digest to the exact manifest bytes. Configuration snapshots retain layer origins and already define hook and MCP validation and execution.

## Goals / Non-Goals

**Goals:** Show the complete executable inventory in one review, keep review separate from execution permission and make a missing package discoverable before work.

**Non-Goals:** No package manager process, shell fallback, native plugin ABI, automatic install or grant. No credential management or new transport.

## Decisions

- Deserialize the same hook and server types as personal configuration. Reject new limits, credential references, invisible commands, disabled entries and ambiguous identities before review.
- Fill absent event lists and aliases only. Treat a named explicit definition as a whole so an override cannot silently add credentials or change the target of a packaged process. Retain the inventory as a personal source. Apply the usual configuration validation and locks.
- Use a bounded package-name to lowercase SHA-256 map in project configuration. Append the category without renumbering previous claims. The declaration binds content, while a local status reports whether the expected digest is enabled.
- Previews use escaped commands and individual arguments. No review or inspection executes content. A package does not gain permission to use tools through a hook or MCP definition.

## Integration contract

Kuru owns the hook's standard streams, lifetime and invocation limits. MCP uses its existing stdio or HTTP transport, tool admission and permission checks. Fixtures exercise real process launches without personal credentials. The workspace supplies only a name and digest, never a remote location.

## Risks / Trade-offs

An executable approved as personal configuration can access anything available to the person's account. Explain that boundary before confirmation. Permit no package-supplied environment expansion or credential fields. An explicit personal or workspace definition hides an entire matching event list or server so those declarations remain independently reviewable.

## Operational surface

The installed Kuru executable lists proposed programs and asks for confirmation in the owning terminal. An unattended caller must present the exact digest. This adds no listener, privileged service, required secret or architecture-specific command. Named programs must already be available to the person's account. Existing hook count and byte limits, one-turn approval checks and MCP transport bounds continue to apply on each target.
