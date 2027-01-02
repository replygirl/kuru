# Design

## Context

An older mise can select the Rust compiler yet fail to match the npm checksum option in the package locks. The soft version only warns.

## Decisions

Use a single string for `min_version`. Mise enforces it when it reads the root configuration, before resolving tools.

## Operational surface

Source builders and maintainers need mise 2027.1.1 or newer. CI already installs 2027.1.1 on every runner. Installing a published binary outside the checkout is unaffected.

## Integration contract

The root minimum matches the `version` input of every `jdx/mise-action` step. The docs app and the delivery npm environment retain their existing pins, checksums and lockfiles.

## Risks / Trade-offs

Rust-only builders on earlier mise releases must upgrade too. The installation guide gives them the required version before they start.
