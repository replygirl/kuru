# Design

## Context

The v0.13.0 public Windows downloads reached the pinned client's timestamp check on both native runners. Its embedded root did not recognize GitHub's newer timestamp signer. The authenticated trust refresh then failed to locate its cache. Staged tests use a loopback release and do not exercise that live certificate.

## Decisions

Give the child a complete temporary profile. Windows known-folder lookup checks that the configured Local and Roaming directories exist. Place them under the child's profile and use the same paths for environment consumers. Derive the candidate config path from the isolated environment so candidate and public runs agree.

Retain the pinned mise version. A client upgrade alone would leave the next trust refresh exposed to the same missing directories. Never inject a trust root or pass the runner's existing profile, tokens or verification settings.

## Risks / Trade-offs

A hardcoded former config path can leave offline acceptance reading defaults. Exercise the native lookup and the real release, and use one path source for the checked configuration.

## Operational surface

The existing native Windows x64 and ARM64 jobs own the profile. A read-only, temporary PR diagnostic runs the existing public verifier against immutable v0.13.0 on both runners. Retain its receipts separately and remove the diagnostic before merge. The original Release run remains tied to its original verifier.

## Integration contract

Windows resolves LocalAppData and RoamingAppData within the temporary user profile. Both must exist and match the declared directories. The standard mise GitHub backend owns all attestation handling. The public verifier independently checks the tag commit, archives, executable, notices, offline reopen and cleanup.
