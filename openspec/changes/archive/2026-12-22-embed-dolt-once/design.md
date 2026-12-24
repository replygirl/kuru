# Design

## Context

Verification and provisioning both use the same slice constant. In an
incremental macOS build the memory library has two object files larger than
the pinned archive. Symbol inspection places verification in one and the
async provisioning body in the other. Both copies survive linking. A build
that places the two functions in the same compiler unit can hide this defect.

## Decisions

Use a private immutable static array for the bytes and borrow it at the
existing slice boundary. The build-verified catalog supplies the length.
Raising the fixture limit would preserve duplicate bytes in shipped images.

## Risks / Trade-offs

A target length mismatch also fails at compile time. The catalog already
bounds the selected archive to 64 MiB and the build verifier still checks
every selected byte. Compare the actual files in each profile, since passing
the size bound alone can hide duplicates.

## Operational surface

Native Kuru executables keep their pinned target-specific Dolt version,
architectures and license inventory. The local offline installation and
update paths, runner topology, listeners, secrets and connection limits
remain unchanged.
