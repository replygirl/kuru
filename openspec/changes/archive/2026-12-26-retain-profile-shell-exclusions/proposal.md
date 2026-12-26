# Proposal

## Why

A named local user stores private data below a shared base. Sending only
that user's leaf to the Linux launcher can expose the original user's and
other named users' data. The Unix launch worker also needs to retain its
private and configuration reservations through cleanup.

## What Changes

- Bind the Linux handoff to the excluded tree and the selected leaf,
  including their checked existing prefixes. Reject stale reservations.
- Preserve kernel path spelling on macOS and hold native reservations
  until the command's cleanup is confirmed.
- Keep the SDK's early child dispatcher, local user selection and the
  platform-specific shell guidance together.
- Isolate the probe's permission to execute its own image. A product built
  with fixture support must use the regular system executable policy.

## Capabilities

### Modified Capabilities

- `shell-confinement` — identify the enclosing exclusion in a restricted launch.

## Impact

Changes the internal Linux launch description, native connector reservation,
platform and command fixtures and related guidance. No memory protocol,
external command option, host facility or dependency is added by this fix.

## Surfaces

- [x] interactive
- [ ] deploy
- [x] integration
- [x] agent-behavior
