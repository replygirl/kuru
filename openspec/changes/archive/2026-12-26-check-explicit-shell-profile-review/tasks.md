# Tasks

## 1. Test the existing behavior

- [x] 1.1 Run the once-only PTY and check that an unavailable choice cannot write the target before an explicit once grant.
- [x] 1.2 Exercise the real CLI matrix with and without an explicit shell profile and check every side-effect sentinel.

## Observed checks

Ubuntu job 160651030913 exposed outdated expectations for the once-only prompt and a serialized shell profile. The real terminal and command authority matrix checks passed on macOS with the corrected expectations and the separate flags-only project. Native Ubuntu rerun remains for the PR.
