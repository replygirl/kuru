# Verification

## 1. Release-list transport [critical]

- [x] 1.1 @regression (agent) time out the first lookup and resolve the same request to a loopback HTTP server on the next attempt -> on the single-attempt client the connection timed out and only one lookup ran. With the fix the second lookup connected to the loopback server and returned the exact bytes in two attempts.
- [x] 1.2 @integration (agent) exercise persistent timeouts and other connection errors through the real client -> the page 2 request retained its exact listing URL and send error after two timeouts or one failed name lookup. The injected resolver never connected to the public host.
- [x] 1.3 @integration (agent) run the published-release suite and the documentation check -> all 20 published-release library tests passed on macOS Arm64. Delivery lint passed for the host and Windows x64 target, and the docs check passed. The synthetic timeout used a local resolver. Hosted Homebrew acceptance is separate.
