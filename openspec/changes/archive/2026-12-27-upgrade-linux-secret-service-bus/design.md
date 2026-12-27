# Design

## Context

Both paths to the Linux Secret Service resolve to the affected zbus 5.x. The keyring v1 feature still brings the older adapter into the lockfile even if Kuru's direct dependency moves forward.

## Decisions

Use the matching native stores through keyring-core. Retain a shared store and the same service and account arguments, without changing global defaults. Select the patched D-Bus client and its compatible Secret Service and store releases together. Drive the asynchronous client at the existing synchronous platform boundary. Keep bounded calls, encrypted value transfer and the existing noninteractive preconditions.

## Risks / Trade-offs

Changing store selection could strand existing records or change prompting behavior. Exercise independent, synthetic records in an isolated store and validate the platform builds. Check the resolved lock for a second copy of the vulnerable client and compare scans at one advisory revision.

## Integration contract

Callers continue to use the platform secret API. No user credentials or keyring migration are required. The Cargo lockfile and native adapter selection must agree across Linux, Windows and macOS.
