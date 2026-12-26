# Design

## Context

The Linux group leader services requests serially. The kernel holds each requesting task while the leader copies arguments and applies the checked operation. The leader and the task have separate process state. A protected component below a directory also needs protection when the command moves its parent.

## Decisions

- Check only the source subtree of a directory rename. Reject protected components, links, mounts, special files, unreadable directories and unbounded walks. Use relative descriptors and recheck identity before publication. Scanning the workspace at startup would add cost to every launch and miss subsequent changes.
- Read the mask from the pinned requester's [procfs status](https://man7.org/linux/man-pages/man5/proc_pid_status.5.html). Use that mask for the isolated broker's file or directory creation so [kernel ACL handling](https://man7.org/linux/man-pages/man2/umask.2.html) stays intact. Never change the calling application's mask.
- Set [child subreaper](https://man7.org/linux/man-pages/man2/PR_SET_CHILD_SUBREAPER.2const.html) on the broker before spawning. This preserves ancestry for [restricted Yama](https://docs.kernel.org/admin-guide/LSM/Yama.html) when an intermediate shell exits. Reap adopted processes without treating their status as the command result.
- Start approved [connections](https://man7.org/linux/man-pages/man2/connect.2.html) in nonblocking mode. Return a caller's own nonblocking result directly. Poll pending blocking connections alongside the listener, with a cap on retained descriptors and checks for withdrawn notifications. Do not spawn a worker per connection.

## Risks / Trade-offs

The leader remains the sole mediator of mutations for this command. A separate writer moving the workspace during a command is outside the documented guarantee. Bound directory checks to the move itself and refuse uncertain or oversized moves. Failure to acquire a required Linux facility must leave the operation refused. No persistent kernel setting, external host or credential is required.
