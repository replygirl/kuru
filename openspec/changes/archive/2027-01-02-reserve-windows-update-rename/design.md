# Design

## Context

Windows Arm64 job 165184004266 reported a sharing violation during
`native-move` in `recovery_keeps_distinct_release_and_local_receipt_limits`.
The fixture and trusted helper both call `move_original`. Their retained
read handle permits renames but allows another reader to deny them. The log
identifies the failed Windows operation only. It does not identify the reader.

## Decisions

- Obtain a second handle to the checked original with DELETE access. Hold
  it through the exact image and candidate checks and one first move. Keep
  the installation lease and the prepared receipt throughout. Release the
  reservation before subsequent publication or recovery.
- Use the existing two-second Windows contention window and 20 ms spacing.
  Only a sharing violation on the non-mutating reservation may wait. A
  persistent holder or a different error stops the operation. Never reissue
  the rename, classify a move as safe to repeat or report progress for
  waiting. Preserve receipt reconciliation for a possibly completed move.
- Exercise the same operation on the fixture and the real update path.
  Keep synchronous waiting on a blocking worker. Retain the actual loaded
  image, interrupted move, size checks, verified original and subsequent install.

## Integration contract

Use the platform's existing
[ReOpenFile](https://learn.microsoft.com/en-us/windows/win32/api/winbase/nf-winbase-reopenfile)
operation. It reopens the held object with DELETE and SYNCHRONIZE, sharing
read, write and delete. A subsequent reader must allow delete sharing.
No delete-on-close flag, new path authority or ACL modification is needed.
The reservation does not guarantee name stability. Revalidate the installed
name, digest, size, identity, candidate and parent before the write.
The existing checked write-through, same-volume move remains authoritative.

## Risks / Trade-offs

An incompatible handle can outlive the wait. Keep that failure explicit
with the original operating system error and retain recovery evidence. A
different source, a changed candidate or an occupied destination still fails.
Test both Windows targets with real handles, including a reader that refuses
delete sharing. Native logs establish behavior on Windows. Cross-target lint
only checks compilation and static policy.
