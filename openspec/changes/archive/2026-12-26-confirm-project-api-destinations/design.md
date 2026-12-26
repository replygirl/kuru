# Design

## Context

The app already holds a checked workspace, memory service attachment, project scope, physical store instance and reviewed configuration at session admission. Each adapter exposes a sealed destination identity. A separate foreground launch may transfer those inputs to an independent exit dream.

## Goals / Non-Goals

Keep the subscription login flow intact. Leave the local demo independent, avoid a second approval database and require no provider access to inspect previous approvals. Per-part routing and fallback ordering belong to later changes.

## Decisions

- Extend the private project record with the connector's existing opaque destination keys. A connection name can be rebound to a different recipient. An origin alone would conflate deployments on different paths or protocols.
- Check at admission, before loading a conversation's catalog. A guard only at completion would let a refused provider receive a credential and discovery request. Exact local retries skip discovery as before.
- Use the existing pre-terminal review stage for a directly selected endpoint. It has a checked project and ordinary terminal input during both launch and workspace handoff. Creating a session first would let a refusal change its catalog. A plain numbered choice works with the screen reader presentation. The default and unavailable input both withhold.
- Reuse the same recognition check on independent admission with initial-use and confirmation disabled. Binding only the foreground's login fingerprint says nothing about an API destination.

## Risks / Trade-offs

- [Two cold starts] → Retain the single initial record under its checked owner lock and the existing zero-count test before publication.
- [Private identifiers on screen] → Display the configured name and connector label only on the interactive terminal. Emit only fixed guidance and a category to unattended callers.
- [Confusion with workspace trust] → Exercise a trusted change of connection and show the separate decision before contacting the new recipient.

## Integration contract

The app uses the checked memory instance and project scope to look up the connector's recipient in private operational state. Approval never enters a transcript or model request. A headless refusal reaches the existing binary exit and error projection after normal admission cleanup. Explicit model discovery, auth, demo, and provider-free inspections remain separate.

## Operational surface

The local CLI and terminal use the project's ordinary private data directory and confirmation file on each platform. Terminal input is read only from an attached local terminal. A separate dream worker can check an existing decision and cannot create one. Isolated localhost peers and temporary stores exercise acceptance without real accounts, global configuration, new services or new runtime dependencies.
