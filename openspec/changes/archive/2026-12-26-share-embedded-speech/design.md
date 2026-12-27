# Design

## Context

The verified byte slice was a Rust constant. Separate code generation units could each emit its backing object. Three distinct offsets in a macOS debug application matched the start of the build input.

## Decisions

Give the model a single static address, keeping the shared borrowed slice type. The byte inventory and checks already belong to the build script. Avoid an application cache and additional work at launch.

## Operational surface

All native targets still use the locally verified object at build time. The package fixture retains its independent file copy and unchanged byte ceiling. The installation and update tests continue exercising the bundled model offline.

## Risks / Trade-offs

A linker may already fold identical bytes. Count occurrences on the affected local target and retain the existing packaging check across platforms without scanning all built executables on each test run.
