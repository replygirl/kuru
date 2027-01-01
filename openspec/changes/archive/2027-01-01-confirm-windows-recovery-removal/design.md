# Design

## Context

Windows can keep an accepted deletion pending until readers that share deletion close their handles. [DeleteFileW](https://learn.microsoft.com/en-us/windows/win32/api/fileapi/nf-fileapi-deletefilew) documents the temporary access denial on new opens. The ordinary helper waits for the name to disappear in this case. The same helper in installer recovery uses synchronous reconciliation and immediately leaves cleanup pending. The observed Arm64 refusal is consistent with either this gap or an actual refusal to delete.

## Decisions

Keep one reconciliation routine for the checked namespace and rollback. A verified replacement advances the durable receipt to published. In the async recovery helper, finish that phase with the same checked cleanup as after parent exit, under the existing lease. Only uncertain removal warrants observation. Require a revalidated directory, the same replacement and checked absence before retiring the backup. Keep the terminal receipt available for the installer's independent verification even for a large helper. Synchronous lock acquisition and failed publication keep their current timing.

## Risks / Trade-offs

A genuine sharing violation must still leave the backup and pending receipt. Never repeat a deletion during the wait, including when another file appears at the displaced name. Use the existing two-second ceiling and 20 ms polling interval. A real reader and paused timer allow a deterministic Windows test without slowing ordinary recovery.

## Operational surface

The trusted helper runs locally on Windows x64 and Arm64 under the installation lease. Native runners exercise the executable and stock PowerShell. No service, network listener, credential, binary version, dependency, package format or release process changes.
