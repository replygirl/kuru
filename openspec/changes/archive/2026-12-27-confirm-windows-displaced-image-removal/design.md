# Design

## Context

The updater calls the platform's checked file removal. A handle that shares deletion can keep an accepted deletion pending. [Windows documents](https://learn.microsoft.com/en-us/windows/win32/api/fileapi/nf-fileapi-deletefilew) that opens may see access denied until the final handle closes. The Arm64 failure showed access denied and a pending receipt. It did not identify the other handle or establish that the name was absent.

## Decisions

Retain the installation lease throughout the post-exit wait. Only an uncertain removal can enter the wait. Probe the same name through the retained directory. Require checked absence and verify the published image again before retiring any recovery evidence. Never repeat the removal in this interval. Ordinary success and rejected deletion avoid the wait. Installer recovery continues using its existing synchronous reconciliation.

## Risks / Trade-offs

A persistent access denial must leave a pending receipt and a usable backup. Bound the extra observation to two seconds with a short asynchronous pause between reads. The regression controls the last handle and the timer independently so a delayed close, timeout and name change have distinct observable outcomes.

## Operational surface

The Windows x64 and Arm64 update helper runs locally after publication under its existing lock and ownership rules. Native hosted runners exercise the helper. No new binary, network endpoint, credential, connection limit, privilege, configuration, release artifact or service is required.
