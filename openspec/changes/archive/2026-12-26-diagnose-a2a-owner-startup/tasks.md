# Tasks

## 1. Keep evidence on failure

- [x] 1.1 Bind the fixture's own owner report in the Windows launcher in apps/kuru-tui/tests/server.rs and check the native argument and environment code with Windows-target lint. Windows x64 server-target Clippy passed on macOS. A native Windows retry remains a CI check.
- [x] 1.2 Release failed launches with the original error and report. Run the local authenticated server and diagnostic checks in the server test target. The authenticated A2A server and seven diagnostic cases passed on macOS. The original native startup stall remains unconfirmed locally.
