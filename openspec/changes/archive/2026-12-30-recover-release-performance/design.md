# Design

## Context

The 128 MiB publication limit was also the installed updater's limit. The
speed profile and even the shipped library overrides were constrained by
it. The last size-focused build took 636 ms for the offline voice check
on macOS arm64 and 228 ms to fit a fixed history. The ordinary speed
build took 180 ms and 90 ms with the same bundled assets. Its roughly
148 MiB binary could not be packaged. Selective extra speed overrides on
the app and synthesizer produced a larger 167 MiB trial image.

## Decisions

Use the ordinary Cargo speed profile, thin LTO, symbol stripping and one
codegen unit. Compare the complete executable with the transition profile
before selecting a final optimization level. Remove unnecessary package
exceptions and leave development, test profiles and feature selection alone.
Use 256 MiB as a release budget for downloads and full expanded inventories.
The 512 MiB receiver and 1 GiB compiler bounds remain independent.
Reject compressed npm packages above the existing 160 MiB publisher guard
during staged assembly while the previous public release is still intact.

## Operational surface

No additional service, runtime downloads, hosted permissions or secrets.
Keep the native release checks and public predecessor resolution intact.
Require the verified, compatible v0.14.0 release to be public before merge.
Do not publish a larger release as part of testing.

## Integration contract

Direct clients through v0.13.1 may update to v0.14.0, then select the desired
release using that updater. The current bootstrap can also install it in
the same directory. Both steps retain the archive and support checksums.
Preserve strict older installer acceptance for compatible inputs and prove
a refused larger core leaves the installation intact. Exercise current
installation and offline generation of all five support files independently.
Manager-owned executables continue to update through their managers.

## Risks / Trade-offs

Larger downloads and more cold-start verification work are measurable
costs. Compare actual downloads, startup medians, speech, token counts and
rendered frames. A successful local transition test cannot establish public
availability. Verify native checks on the PR and the published predecessor
before merging. Leave the normal main and Release checks mandatory.
