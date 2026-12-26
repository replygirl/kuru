# Tasks

## 1. Bind native memory records

- [x] 1.1 Add a fixed service and checked envelope in `kuru-platform/src/secret.rs` and pin transient-secret cleanup. Exercise mixed service, generation, existing MCP and typed error fixtures.

## 2. Prepare owner-side key management

- [x] 2.1 Add a private identity, recovery codec and typed failures in `kuru-memory/src/sealing.rs`. Show fresh recovery and failed reads touch no unrelated records.
- [x] 2.2 Serialize key admission and recovery acknowledgement against a checked data directory. Exercise real contention, interrupted display, native readback and marker substitution.

## 3. Verify integration

- [x] 3.1 Verify both packages with focused tests, host and Windows-target lint, typecheck, formatting, repository and Cospec checks. Record the local versus CI boundary.
