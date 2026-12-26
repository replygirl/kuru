# Verification

## 1. Observed behavior [critical]

- [x] 1.1 @regression (agent) Exercise public digest discovery with the observed missing listing, empty pages, malformed responses and failed verifications -> Seven discovery and verification tests passed, including malformed pages and failed verification. The live verify-upstream command matched the pinned v2.3.5 release, commit, size and digest of all four Dolt archives. Each public query returned no-public-listing with zero verified attestations. This does not establish an upstream signer.
- [x] 1.2 @unit (agent) Exercise both attestation verifications against a measured candidate -> The measured-candidate test confirmed both exact verification commands and their rejection paths. Delivery Clippy passed with warnings denied. No Kuru release was dispatched or published.
