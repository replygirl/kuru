# Verification

## 1. Native publisher verification

- [x] 1.1 @regression (agent) Send the delivery verifier's requirement to the native Apple tools and exercise actual code signature verification -> The macOS csreq regression failed on the original argument and passed with the literal marker. All three signing policy unit tests and six signing integration tests passed, including native rejection of an ad-hoc signature. Repository tooling lint passed.
- [x] 1.2 @integration (agent) Verify a correctly signed Developer ID executable and reject the wrong team -> Both checks used the production signing-prepare and signing-verify commands on a private copy of the signed Docker CLI. Verification accepted team 9BNSXJN65R and rejected ABCDEFGHIJ with the native requirement evaluation diagnostic.
