# Tasks

## 1. Test the existing behavior

- [x] 1.1 Update the clipboard case to verify the path input, the original draft and the selected image on the appropriate frames. Exercise capture, removal and submission with the private PTY fixture.
- [x] 1.2 Verify `/config set` on a real PTY with the project and local files, including the wrapped precedence notice and next-launch warning.

## Observed checks

All five selected macOS PTY cases passed, including clipboard capture, removal and submission, the project and local `/config` modes and the three voice scenarios. The clipboard fixture required exactly the last prepared image. The two CI failures came from Windows and Ubuntu respectively. Native reruns use the pull request checks.
