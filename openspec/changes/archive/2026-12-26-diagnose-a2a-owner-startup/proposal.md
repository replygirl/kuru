# Proposal

## Why

Windows job 160695452834 failed during an A2A server open. The client
reported a stalled database open but the Windows launcher never requested
owner diagnostics and early errors bypassed the fixture's report.

## What Changes

- Pass the isolated owner diagnostic path on Windows as on Unix.
- Use the fixture's checked release path on failed server startup.

## Impact

Only the real A2A CLI test harness changes. Keep the production progress
deadline and the same assertions on the server and its shutdown.
