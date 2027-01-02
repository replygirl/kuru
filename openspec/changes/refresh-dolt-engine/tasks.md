# Tasks

## 1. Bundled engine

- [x] 1.1 Inspect the release and measure the unmodified upstream archives, then verify the proposed manifest with the package-owned evidence check and save the full receipt.
- [x] 1.2 Update the pinned Go module, ICU and cross-compilers, regenerate the Linux build lock and compare the resolved checksums with upstream.
- [ ] 1.3 Record the Windows Arm64 pins from two byte-identical CI builds, verify the local import offline and recheck the upstream receipt.
- [ ] 1.4 Align fixture expectations and documentation, then verify live memory, archive and delivery behavior and record local and CI results separately.
