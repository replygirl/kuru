# Tasks

## 1. Native mise fixture

- [x] 1.1 Select only the implicit oversized Cargo debug input in windows_mise.rs and mise_acceptance.rs, and check release, explicit and boundary cases with focused delivery tests.
- [x] 1.2 Add a delivery test-support ZIP writer with checked Cargo snapshot reads. Verify a hard-linked executable and bundled documentation survive byte-for-byte under finite limits.
- [x] 1.3 Verify integration with x64 Windows Clippy for the native mise target and formatting checks. Record the host checks here and leave actual native installation and staged acceptance to their existing Windows jobs.

## Verification

- On macOS, the four tests in `kuru-delivery --test windows_archive` passed with all features. A hard-linked native executable produced identical ZIP bytes from the release and fixture writers. Explicit oversized input hit the shipping guard, and oversized Cargo input hit the fixture guard.
- Four delivery library tests passed for inventory accounting, same-size mutation and name replacement, linked input and refusal of linked outputs.
- A local round trip used a 191,475,696-byte Cargo-built Kuru runtime test executable. The 71,847,392-byte ZIP preserved the executable SHA-256. The ordinary release writer refused the source and the ordinary release reader refused the archive.
- Clippy passed with warnings denied for `windows_mise` and `windows_archive` targeting `x86_64-pc-windows-msvc`. Both packages passed `cargo fmt --check`.
- This macOS host cannot run native Windows mise. The existing Windows jobs still exercise the actual Kuru executable and the exact staged candidate separately. No staged release, live installation or publication was performed.
