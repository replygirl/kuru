# Verification

## 1. Observed behavior [critical]

- [x] 1.1 @regression (agent) Compare construction of the affected async operation before and after the fix -> On Windows x64 jobs 160651016400, 160650474745 and 160651031132 failed in the same layout case with STATUS_STACK_OVERFLOW. On macOS arm64 the open future held 8,296 bytes. The original unoptimized poll frame for the combined test reserved 646,288 bytes. After separating the three harness lifetimes, their frames reserved 205,392, 318,960 and 92,448 bytes, and the largest remaining driver frame reserved 78,288. These are local compiler measurements without measurement code in the fixture, using the normal thread size. Windows execution stays with CI.
- [x] 1.2 @integration (agent) Reopen the moved context in the original fixture on normal test threads -> The same moved-context case, note-correction case and async closing-scope guard all passed on macOS arm64 with the prepared local Dolt supervisor. The original editor, privacy checks, two reopens and final refusal remain in the fixture. No production or thread setting changed.
