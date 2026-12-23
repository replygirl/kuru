# Tasks

## 1. Headless context boundary

- [x] 1.1 Verify the failing Windows estimate against the fixture and separate the current request from the oversized historical row.
- [x] 1.2 Run the real CLI fixture, proving JSON output, session identity, privacy and storage preservation.

## Evidence

Windows check 158098923672 reported 3922 input tokens and a 256-token reserve against 4000. The updated macOS built CLI fixture passed with a deliberately oversized prior row, explicit session resumption, a current response containing the follow-up, no sentinel on either stream, and the sentinel present in durable export. Windows execution remains for full native CI.
