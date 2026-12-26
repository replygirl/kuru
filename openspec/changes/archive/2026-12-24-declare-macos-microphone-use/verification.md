# Verification

## 1. Recording metadata [critical]

- [x] 1.1 @integration (agent) Inspect the native Mach-O application -> A native application build passed the embedded property list test. /usr/bin/otool -X -P found the purpose in the actual Mach-O and plutil checked the source plist.
- [x] 1.2 @integration (agent) Sign a private macOS executable and inspect its entitlements -> The macOS signer tests ad hoc signed a private executable, verified the signature and audio input entitlement, and rejected that identity as a publisher. No real signing identity, microphone, or account was used.

## 2. Release discipline

- [x] 2.1 @regression (agent) Run the isolated production signer tests, shell lint and format checks -> All six macOS signing cases passed, including the simulated production argument and cleanup paths. ShellCheck, plutil, native Clippy for signing and embedded_runtime, workspace formatting and git diff --check passed. No release or notarization was requested.
