# Design

## Context

A pending overlapped operation, filesystem anchor or process observer carries a native lifetime. A second assertion about its presence can hide the obligation to settle it before release.

## Goals / Non-Goals

Keep the existing safe boundary and supported-host semantics. Add no public fallback API, unreviewed unsafe code or inferred ownership from a process ID.

## Decisions

Bind the retained value when starting or completing each operation. Keep checked paths fallible and perform all name checks before filesystem effects. Recover lock contents only when every change is a complete replacement or serialization alone. Using a guessed default or stale path could release the wrong resource.

Apply these changes independently in the filesystem, process and pipe owners. No format transition is required.

## Risks / Trade-offs

- [Risk] Moving an in-flight descriptor can invalidate a native reference → keep pinned operation storage and the existing pending-operation cleanup path.
- [Risk] A missing process observation appears to authorize disposal → retain the child until the existing cleanup proof completes.

## Seam ownership

`Directory` and its platform backend own names and publication. The process group retains the root and any active observer. The pipe owner holds every request, buffer and cancellation handle through completion.

## Integration contract

Unix group cleanup still signals before reap. Windows operations still settle against their original request and handle. Directory publication keeps the distinction between rejection and uncertain post-effect state. No kernel, account or desktop settings are changed.
