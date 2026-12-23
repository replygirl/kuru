# Proposal

## Why

A valid tool result can arrive after the current fixed request lifetime even when its server keeps sending data. MCP, OAuth and web fetch need to recognize that progress while still closing stalled transports and preserving cancellation and uncertain outcomes.

## What Changes

- Detect lost I/O progress on MCP HTTP and stdio calls, shared outbound HTTP requests and public web fetch. Keep connection setup, byte, redirect and notification safeguards.
- Keep browser authorization valid only through the original state lifetime. Detect silent callback connections independently. Honor the device grant's issue time, expiry, polling interval and server-requested slowdown.
- Keep cancellation, alias-local errors, checked credentials, destination policy and conservative replay rules intact. Record the classified waits and prove them with controlled clocks and native fixtures.

## Capabilities

### New Capabilities

### Modified Capabilities

- `provider-tools` covers observable progress on outbound protocol requests and their existing response bounds.
- `mcp-oauth` covers callback silence and issuer-directed device grant timing.
- `web-fetch` replaces a fixed total with stalled resolution, connection or response detection.

## Impact

The changes stay in the connector package, protocol documentation and their tests and specs. They preserve existing request shapes, credential formats and permission policy. Provider inference, native subscription login, process shutdown, hook and shell policy, memory, installer and updater timing are separate changes. No new dependency, configuration, credential, migration or deployment step is planned.

## Surfaces

- [x] interactive — existing MCP login and tool outcomes
- [ ] deploy — no deployment topology change
- [x] integration — MCP, OAuth and outbound HTTP
- [x] agent-behavior — an admitted tool can return a result while still progressing
