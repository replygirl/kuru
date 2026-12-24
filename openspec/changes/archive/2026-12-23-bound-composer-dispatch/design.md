## Context

The default test worker aborts while retaining the real terminal startup, local command and completion futures in one fixture. The macOS debug terminal command dispatcher reserves 884,512 bytes of local stack per poll. Each session action retains a separate large asynchronous catalog operation in its dispatch arm. The session command check also failed. The longer slash-command test reached its manual dream before overflowing. Its own poll frame reserved more than 476 KiB of locals across the command calls, including a driver startup retained inline by the test helper. The async queue must still be exercised without enlarging worker stacks.

## Decisions

Move the control driver's existing heap pin to the catalog operation used by both clients and local commands. Also pin the driver's startup in the test-only turn helper. Ordinary production turns do no extra work. Keep the test wrapper itself unchanged.

## Risks / Trade-offs

A heap allocation has a cost. Prefer a single setup or command boundary instead of enlarging stacks for every task.

## Operational surface

The native terminal and memory checks run against an isolated project with the package-prepared supervisor and the existing demo provider. The check does not need external access, ports or credentials.
