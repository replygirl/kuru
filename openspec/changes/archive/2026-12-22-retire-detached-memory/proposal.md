# Proposal

## Why

After the last Kuru client leaves, the project service can keep the Dolt engine alive for up to five minutes. Closing a session should release that background work as soon as its accepted requests are settled.

## What Changes

- Retire the checked service after its last attachment task joins, with no idle window. Preserve startup handoff and settle accepted work even when the client disconnects.
- Keep the legacy idle key valid under the existing parser and schema. It has no effect on service lifetime.
- Verify the shutdown and restart path with native processes and update the memory and configuration guides.

## Capabilities

### New Capabilities

### Modified Capabilities

- `project-memory-service` — final detach, ordered retirement and checked restart
- `configuration-schema` — compatibility for `memory.service_idle_timeout_secs`

## Impact

The owner loop, compatibility metadata, lifecycle and CLI fixtures, and docs change together. Successive standalone commands may pay for a fresh service start. No new dependency, protocol version, storage format, provider change or migration is required.

## Surfaces

- [x] interactive — completed standalone commands and later invocations
- [ ] deploy — existing process topology
- [x] integration — configuration schema and existing native launch inputs
- [ ] agent-behavior — existing turn and dream behavior
