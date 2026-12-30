# Design

## Context

The Add-Type guard tested for a name shared with v0.4.2 and v0.13.1.
The CLR keeps that type in the process across script invocations.
A fresh installer could therefore run the old fields and methods.

## Decisions

Use a distinct name for the new C# bridge and all references to its
nested types. Preserve the guard so a second run of this script can
reuse the correct implementation. Keep the old script byte-identical.

## Operational surface

Stock Windows PowerShell 5.1 on x64 and Arm64 runners. No connection,
secret, service, deployment or target-selection change.

## Integration contract

Stock Windows PowerShell 5.1 must be able to load the retained x64
installer and then the current one in one process, with the narrow and
current classes coexisting. Verify the installed bytes, support, staging
and permissions through the existing native fixture. The old reader
refuses Windows on Arm, which still exercises the current installer.

## Risks / Trade-offs

Future incompatible bridge changes need a new type identity. The compiled
helper remains local to the process and uses the same native operations.
