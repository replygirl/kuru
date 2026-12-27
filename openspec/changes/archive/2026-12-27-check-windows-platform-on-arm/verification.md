# Verification

## 1. Pull request scheduling

- [x] 1.1 @integration (agent) Run the planner against a Windows platform change and unrelated diffs -> On macOS, the plan for cf7fe9978 to 85b97620a placed platform alone in batch 3 on Ubuntu, macOS and Windows x64, plus one platform-only Windows Arm entry. The selector returned 175 filters including the AppContainer probe. Plans for cf7fe9978, 8e20864f5 and 542938815 against their parents stayed byte-identical. The mixed edit, deletion, unrelated platform and workflow assertions passed.
- [~] 1.2 @runtime (agent) Observe a qualifying pull request on GitHub Actions windows-latest and windows-11-arm -> defer: local checks cannot exercise the hosted runner toolchains or gate. This CI-only diff does not itself select the Arm worker.
