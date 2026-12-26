# Design

## Context

A private operation needs the exact leaf while a shell needs the outer
exclusion. A saved setting and an invocation override can select different
leaves on consecutive calls. The original default configuration is ordinary
user input and may be managed through hard links.

## Decisions

- Compare file identity with named settings only for a multiply linked
  default configuration. Keep explicit overrides and named configuration
  subject to single-link admission. Preserve reserved path checks before
  consuming content.
- Resolve the shell policy against the existing enclosing anchor, or its
  longest retained prefix if absent. Keep leaf verification independent.
- Render follow-up guidance with a validated name. Explicitly carry default
  so a later preference change cannot retarget the command.

## Integration contract

Rust callers can set a local profile on the existing builder. Preparation
validates it through the shared launch resolver. An omitted choice follows
the remembered selection. The sample pins default explicitly.

## Risks / Trade-offs

Hard links do not identify a privileged original. Only multiply linked
default settings require a lookup of potential named settings in the local
profile directory. This is organizational separation within one OS login.
Keep ordinary configuration reads bounded and private state checks strict.

## Operational surface

The existing CLI and host binaries run on supported native targets with
isolated local data and configuration fixtures. The policy test uses the
macOS kernel. This change adds no service, listener, secret, deployment
dependency or connection.
