# Tasks

## 1. Test the existing behavior

- [x] 1.1 Check a structured refusal on each populated demo project with no unexpected disclosure to the mock endpoint.
- [x] 1.2 Verify first access, authenticated inference, rejected credentials, and store shutdown using the installed binary. Preserve the sealed overlap on the original fresh protected store.
- [x] 1.3 Exercise the staged package round trip and document which native checks still run in CI.

## Observed checks

The original direct-install run stopped at provider_destination_unconfirmed after the first offline conversation. The corrected installed-runtime target passed all ten tests locally against a release executable on Apple Silicon. It exercised the cold install and self-update, a refusal before a completion, first-use loopback requests, rejected credentials and memory shutdown. The native npm launcher installation passed offline. The release-input run excludes the credential-backed isolated seal overlap, which remains enabled in ordinary native CI. Other platforms remain with CI. No publication or account use.
