# Verification

## 1. Windows update cleanup [critical]

- [~] 1.1 @regression (agent) Hold a delete-sharing reader on the real displaced image until the post-exit helper suspends, then release it -> defer: A macOS host cannot execute the Windows file disposition path. The Windows-target build checked the new test with a real delete-sharing reader. Windows CI must confirm that closing it finishes the receipt and removes the backup.
- [~] 1.2 @integration (agent) Keep the reader through the wait or bind another file at the old name -> defer: The new Windows-only test also covers persistent denial through the virtual deadline, later recovery, a new occupant and a modified installation. Windows CI must verify the original recovery evidence stays intact in each refusal case.
- [~] 1.3 @e2e (agent) Exercise the large local executable in both modes on Windows x64 and Arm64 -> defer: [Windows Arm64 before the fix](https://github.com/replygirl/kuru/actions/runs/52095695853/job/161085186985) failed after publication with a pending receipt and access denied on the displaced name. The full native runs must check both large-image modes on Windows x64 and Arm64. macOS cannot launch the Windows update helper.

## 2. Portability

- [x] 2.1 @integration (agent) Check host formatting, Windows compilation and installation documentation -> The delivery package's Windows-target Clippy task compiled the helper and tests. All four host update trace tests and three channel tests passed. Workspace formatting, installation documentation build, local links and anchors passed.
