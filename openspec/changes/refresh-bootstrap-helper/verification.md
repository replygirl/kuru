# Verification

## 1. PowerShell retry [critical]

- [x] 1.1 @regression (agent) Compare the actual retained, v0.13.1 and current guard identities and companion fields before and after -> Compared the declared guard and required fields in the retained v0.4.2 script, public v0.13.1 source and current script. Both older definitions selected a 128 MiB helper missing the two recovery fields before the fix. The new guard selects NativeV2, with the 512 MiB bound and both fields. The unmodified retained script has SHA-256 2425cfa02eea191752a7617b3c1cafffdd96f584348a36ea9c9b0e938d97084d.
- [ ] 1.2 @e2e (agent) Run the checked Windows bootstrap tests and verify the historical fixture -> Both scripts coexist and the current one installs the expected bytes and shell support.
- [x] 1.3 @integration (agent) Run host and Windows lint, formatting, repository and Cospec checks -> Formatting, host and Windows-target delivery Clippy, tooling lint, repository invariants, strict Cospec validation and all 84 living specs passed.
