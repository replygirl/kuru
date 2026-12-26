# Verification

## 1. Observed behavior [critical]

- [x] 1.1 @regression (agent) Duplicate a held gateway service descriptor and try a second acquisition before and after release -> Before the fix, a duplicate of the service descriptor blocked the next owner. The same fixture now rejects overlapping acquisition and immediately allows acquisition after release with the duplicate open.
- [x] 1.2 @integration (agent) Check pairing, dispatch and registration ownership -> The 11 focused gateway record, enrollment and dispatch tests passed on macOS. Host and x86_64-pc-windows-msvc application and test Clippy passed. Native Windows behavior awaits CI.
