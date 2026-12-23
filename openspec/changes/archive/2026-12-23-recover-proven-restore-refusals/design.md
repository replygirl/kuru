# Design

## Context

The native Windows remap, historical dirty restore and managed backup fixtures all refused activation with access denied. The copy observer now holds an Arc to the data directory for the life of the image stage. A checked Windows descendant handle can prevent a directory move even when the child process and its reader tasks have been reaped.

## Decisions

Consume the stage once all native workers have joined. Require exclusive ownership of both it and its observed data directory, revalidate each, and release the descendant before the one checked move. Retain the maintenance permit through lifecycle verification and the move. Retrying the same operation with the same open handle would leave the cause in place.

## Risks / Trade-offs

If any observer survives, refuse publication and keep the private stage. Cancellation still wins before the move and a completed publication remains final. Leave unrelated publication paths and transient-error handling unchanged.

## Operational surface

This affects the existing local `kuru memory restore` command, particularly on Windows. It uses the same bundled Dolt and maintenance lease on all native targets. No additional secrets, listeners, connection slots or processes are needed.
