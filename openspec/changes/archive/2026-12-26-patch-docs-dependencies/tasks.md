# Tasks

## 1. Refresh the flagged dependencies

- [x] 1.1 Check every resolved copy of the three affected packages against the minimum patched versions before and after the lockfile update. Verify that each resolved integrity value matches the npm registry.
- [x] 1.2 Update the app-owned plug-in pin and affected transitive resolutions. Use a clean locked installation, inspect the resolved tree and verify that the generated site, links and text exports pass docs:check.
