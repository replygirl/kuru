# Tasks

## 1. Observe real deletion and recovery

- [x] 1.1 Extend windows_update.rs with a reader that shares deletion. Verify a refusal, a delayed deletion and ordinary cleanup against the recorded operation and final namespace.
- [x] 1.2 Check the fixture with Windows-target lint and the trace parser tests. Record the native execution requirements for Windows x64 and Arm64.

## Evidence

The failed Arm64 job recorded cleanup after parent exit at 3,229 ms and pending cleanup at 5,535 ms with access denied on the old name. Windows documents [deletion pending handle close](https://learn.microsoft.com/en-us/windows/win32/api/fileapi/nf-fileapi-deletefilew). The trace alone cannot identify the reader.

Windows-target Clippy checked all delivery targets. Workspace formatting, all three helper trace parser tests and the Unix interruption fixture passed on macOS. A native Windows process and stock PowerShell are required to verify all three reader cases. The Windows PR job and the Arm64 main partition supply that evidence after submission.
