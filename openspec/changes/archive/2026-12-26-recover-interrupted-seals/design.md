# Design

## Context

A seal intent can survive a reboot. Unix mount numbers can change across that boundary. Live cleanup still needs the exact directory objects under the held memory parent. Separately, polling a terminal interrupt listener affects the rest of the process. A short-lived reader can leave a subsequent memory open or dream without an active listener.

## Decisions

- Rebind only the Unix device component of persisted siblings to the current memory parent. Preserve the raw control bytes for conditional removal. Require exact object IDs, checked sibling names and current handles as well as the activation, instance and protection checks. Windows retains the recorded serial number.
- Keep the invocation signal through enrollment, memory opening and dreaming. Skip the enrollment reader for existing projects and wait for the owned operations to finish cleanup on interruption.
- Report unverified staging as a reason to preserve and inspect the indicated copy. Refuse the operation as before.

## Risks / Trade-offs

An unrelated directory on a different mount can have the same inode number. Reject any candidate outside the current parent volume and retain all lease checks. Waiting for safe cleanup after an interrupt can delay process exit.

## Operational surface

The existing local CLI, private memory owner and terminal keep their current
lifecycle and privileges on each host. No new service, connection or key is
required. Real recovery and interruption checks use private fixture directories,
synthetic recovery material and the bundled database. Unix remount behavior is
tested by changing only the recorded device number on the fixture.
