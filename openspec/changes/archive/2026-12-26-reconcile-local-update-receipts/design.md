# Design

## Context

The version 1 receipt records a copy of the running image as the recovery helper. In v0.12.0, `prepare` calls `recover` even for a complete receipt. Its `image` check rejects the larger helper before checking the installed replacement.

## Decisions

Bound the replacement separately from the local images. Keep the receipt while the original process is alive, the displaced file is busy, or recovery is uncertain. After normal verified cleanup the helper can retire an incompatible receipt while it still holds the lock. During explicit recovery the installer needs the helper's terminal receipt to verify the installed file after reacquiring the lock. Let that caller retire the record after verification. Preserve ordinary completed receipts and the trusted helper cache.

## Operational surface

The existing Windows x64 and Arm64 jobs exercise the stock PowerShell 5.1 installer and native update helper. The isolated tests need local fixture binaries and no service, new listener, secrets or externally published artifacts.

## Risks / Trade-offs

Retiring a record too early could lose evidence of a failed update. Keep the pending state until replacement checks and removal of the displaced file and backup have all succeeded. A crash after recording completion can be reconciled through the same PowerShell recovery entry point.
