# Tasks

## 1. Test the existing behavior

- [x] 1.1 Check termination and lack of output in the Windows native Job rejection fixture, including a bounded wait for the last writer.
- [x] 1.2 Check the real RPC worker consumes or releases every accepted close and its hold after failed startup, keeping the sender alive during verification.
- [x] 1.3 Run the focused connector tests and Windows platform cross-target checks. Record native-only and mutation evidence separately.

## Observed checks

The real exit race failed in the second round with the worker’s retirement call temporarily replaced by a drop. With the production worker restored, the focused test passed and ten more runs each released all accepted holds across 100 failed starts. Host connector Clippy passed. Windows x64 and Arm64 platform lint passed with the separately corrected control and console fixtures. Native Windows CI must exercise the pipe EOF check. The Windows termination call was kept intact throughout.
