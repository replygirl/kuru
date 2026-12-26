# Tasks

## 1. Preserve the actual engine origin

- [x] 1.1 Carry the verified Windows ARM64 compilation receipt through the reusable cache and expose it to Release. Exercise the actual build and restore checks with valid and invalid isolated input fixtures. Document what that receipt proves.
- [x] 1.2 Measure the pinned compressed engine in final executables with bounded work. Document the distinction between an observed archive digest and the executable pin. Exercise both formats, misleading headers, duplicate and missing evidence.

## 2. Attest and verify final bytes

- [x] 2.1 Bind the complete checked candidate and engine inventory to dispatch and selected version commit. Test malformed, stale, duplicate and tampered candidate evidence through the maintenance helper. Describe the two commit identities in the release guide.
- [x] 2.2 Isolate privileges and gate native staging on both verified statements. Check the actual workflow and mutated pins, permissions, dependency and signer arguments. Publish the verification commands, their limits and the evidence needed before a level claim.

## 3. Integration checks

- [x] 3.1 Run delivery contract checks, formatting, lint, lockfile, documentation and Cospec gates. Record local observations separately from hosted checks that require a release.
