# Verification

## 1. Native Windows trust refresh [critical]

- [ ] 1.1 @regression (agent) exercise both Windows known-folder lookups in a child running with the acceptance environment -> detect the missing directories on the original profile and resolve both inside the corrected profile
- [ ] 1.2 @runtime (agent) run the pinned public verifier against v0.13.0 on Windows x64 and ARM64 -> ordinary verified installation, matching bytes, cold offline conversation, durable reopen and cleanup on both targets

## 2. Shared acceptance environment

- [ ] 2.1 @integration (agent) run delivery checks for the new profile and the candidate configuration path -> existing isolation and configuration checks pass
- [ ] 2.2 @integration (agent) review the final branch and verification artifacts -> retain independent diagnostic evidence without changing release authority or keeping a one-off job
