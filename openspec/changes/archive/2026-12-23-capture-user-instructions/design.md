# Design

## Context

Project capture feeds both a reviewed manifest and a composed prompt. Nested discovery rebuilds the project body and skill selection rebuilds the prefix. The launch already supplies a user directory to prompt discovery and a checked exclusion for private state.

## Goals / Non-Goals

Keep repository ordering, limits, request accounting and review intact. This adds one text source with no imports, editing command, new trust decision, or shell restriction.

## Decisions

- Keep user content in the invocation snapshot outside the project cache. Prefix the existing shared projection after repository capture so no user text can displace a reviewed source. A runtime read on each request would make post-review edits visible mid-session.
- Check the resolved directory and file against the workspace and private state using native identities. Omit ambiguous user sources with bounded notices. A spelling check alone misses links and filesystem aliases. Only the standing user file admits an explicitly resolved leaf link.
- Use the existing file-tool path and retained-directory checks for the user directory. Match ordinary built-in mutations before writing, including missing names. User file protection supplies no positive evidence about the origin of existing content.
- Keep the environment resolver shared across launches. Explicit configuration selects settings only and never supplies a user prompt directory.

## Risks / Trade-offs

- A large standing prefix consumes model context. Keep a separate source bound and use ordinary prompt accounting.
- A checkout switch can change which paths overlap. Recheck the retained source against the active workspace and never silently substitute new bytes.
- A missing user directory can appear after startup. Retain a path reservation for writes without creating it.

## Operational surface

The installed CLI reads a single optional local file on each supported host. Omission notices use existing launch diagnostics. No service, listener, container, new secret, binary or connection setting is needed.
