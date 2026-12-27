# Tasks

## 1. Native isolation

- [x] 1.1 Exercise a fresh restricted identity in the Windows process fixtures and compare stdio, module import, file access and listener outcomes with the stock control.
- [x] 1.2 Determine whether a profile must exist at process creation and whether its storage grants unintended file access. Record the exact failing operation and verify cleanup of each successful registration, including retirement before resume.
- [x] 1.3 Check job membership and descendant authority in the same fixture, run Windows target lint and record observed results separately for both Windows architectures.
- [ ] 1.4 Retain the no-grant launch with both network settings and verify exact capabilities and effective access before resuming the process. After stock startup, remove and verify package storage before the workload. Keep storage and direct file denials under regression test.

## Native comparison

- Unregistered creation returned Win32 2 on [x64](https://github.com/replygirl/kuru/actions/runs/52155148524/job/161275305289) and [Arm64](https://github.com/replygirl/kuru/actions/runs/52155148524/job/161275305314). With registration the less privileged process needed event registration for normal PowerShell logging. No logging setting was changed.
- A class 46 query failed with Win32 87 on [both hosts](https://github.com/replygirl/kuru/actions/runs/52157002498). Before resume, require Job membership, a matching AppContainer SID, an exact set of enabled capabilities and [effective kernel access checks](https://learn.microsoft.com/windows/win32/api/securitybaseapi/nf-securitybaseapi-accesscheck) on an identification duplicate. Its own package grant must work and a grant to All Application Packages must fail. A failed API call is never evidence of denial.
- [x64](https://github.com/replygirl/kuru/actions/runs/52158012474/job/161284300992) and [Arm64](https://github.com/replygirl/kuru/actions/runs/52158012474/job/161284301003) reached the registered package's cache and temporary files. Without the COM capability both less privileged processes timed out. Terminating the owned Job reaped each process.
- With registry reads, instrumentation and COM at `66f6b23d0`, [x64](https://github.com/replygirl/kuru/actions/runs/52158954167/job/161287323533) and [Arm64](https://github.com/replygirl/kuru/actions/runs/52158954167/job/161287323445) ran stock PowerShell twice inside the same Job. Both generations read the deliberately granted test file, wrote to the explicitly granted scratch folder and refused 18 other operations each, including hard links, the local pipe, TCP and all five storage probes after profile deletion. The tests created only fresh profiles. Deleting the profile before resume preserved module startup and closed the default writable cache. Host, Windows x64 and Windows Arm64 Clippy passed.
