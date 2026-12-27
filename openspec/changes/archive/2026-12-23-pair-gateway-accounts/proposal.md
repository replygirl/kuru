# Proposal

## Why

A message transport can attest to an account and conversation but cannot choose a project or grant access. Different adapters need the same local decisions before a session or its memory can be opened.

## What Changes

- Introduce the platform-neutral `kuru-gateway` package and checked, versioned local access records for authenticated delivery coordinates.
- Scope a short-lived single-use invitation to the account. Require a local pairing decision, separately declaring ownership and approval rights.
- Keep disabled groups and unrelated messages inert. Separate sender and conversation bindings, including private rooms and threads. Require successful disclosure before session use and local review before redirecting to an existing session.
- Bind a recent delivery to its original session binding before dispatch. Reject stale events and attempts to replay an old event into a new session.
- Translate Telegram Bot API messages, Discord gateway events and Slack Socket Mode envelopes into the same authenticated event and channel-specific reply payloads. Keep credentials, connections and platform acknowledgements in the eventual transport.
- Register package checks, native CI, blocking-call review and coverage. Document the access contract without advertising an operational channel prematurely.

## Capabilities

### New Capabilities

- `messaging-gateway` — closed sender authorization, disclosure and audience-aware session selection.

### Modified Capabilities

None.

## Impact

A new workspace member uses existing workspace dependencies, test tools and native targets. There is no service launch, network dependency, new authority in project configuration or change to the memory protocol. This is the account-policy step of the messaging gateway. The executable integration, private filesystem adapter, credentials, live transports and actual session handoff follow separately.

## Surfaces

- [ ] interactive
- [x] deploy — native CI package execution and coverage inventory
- [x] integration — checked serialized records and adapter-side coordinate contract
- [ ] agent-behavior
