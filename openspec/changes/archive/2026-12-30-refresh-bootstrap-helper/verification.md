# Verification

## 1. PowerShell retry [critical]

- [x] 1.1 @regression (agent) Compare the actual retained, v0.13.1 and current guard identities and companion fields before and after -> Compared the declared guard and required fields in the retained v0.4.2 script, public v0.13.1 source and current script. Both older definitions selected a 128 MiB helper missing the two recovery fields before the fix. The new guard selects NativeV2, with the 512 MiB bound and both fields. The unmodified retained script has SHA-256 2425cfa02eea191752a7617b3c1cafffdd96f584348a36ea9c9b0e938d97084d.
- [x] 1.2 @e2e (agent) Run the checked Windows bootstrap tests and verify the historical fixture -> Windows x64 job 163652351894 in PR run 52863943219 passed stock_ps51_enforces_archive_and_decoded_output_limits_before_publication. A single stock PowerShell process ran the retained installer and the current one, checked both helper limits and the large bit offset, and installed the exact CLI and matching versioned support. The historical script remained byte-identical.
- [x] 1.3 @integration (agent) Run host and Windows lint, formatting, repository and Cospec checks -> Formatting, host and Windows-target delivery Clippy, tooling lint, repository invariants, strict Cospec validation and all 84 living specs passed.
