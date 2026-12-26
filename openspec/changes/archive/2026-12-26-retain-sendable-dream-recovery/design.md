## Context

The Windows pipe owns mutable completion state. Holding a shared reference to it across a suspension would require Sync. Recovery needs the authenticated locator and expected identity alone.

## Decisions

Take the same factory used by ServiceAttachment::fork before the async connection operation. Keep the old slot until that connection succeeds. Do not relax the scenario types or add a transport trait implementation.

## Integration contract

The memory facade refreshes each disconnected attachment through its own factory. The platform continues to own the native handle. The RPC shape, process ownership and service identity checks stay intact.
