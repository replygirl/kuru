# Tasks

## 1. Separate workspace access from storage

- [x] 1.1 Capture and test one retained private directory exclusion, including a
  missing directory and identity changes.
- [x] 1.2 Apply it to workspace file reads, listings, searches, edits and undo,
  and keep allowed sibling files usable.
- [x] 1.3 Apply it to automatic workspace config and prompt discovery. Preserve
  the checked storage access and launch from containing or interior directories.

## 2. Verify normal launches and update documentation

- [x] 2.1 Regress the default contained-data launch using a real isolated
  conversation. Check the same workspace identity and isolated private state.
- [x] 2.2 Update the configuration and installation docs. Run the focused
  suites and retain the repository CI gates.
