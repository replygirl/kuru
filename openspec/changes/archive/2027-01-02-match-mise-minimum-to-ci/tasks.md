# Tasks

## 1. Enforce the CI version for checkouts

- [x] 1.1 Exercise locked tool selection on the older releases before and after making the root minimum a single required version. Confirm that the diagnostic identifies the required version, all workflow pins match, and locked setup succeeds with the CI version without changing any lockfile.
- [x] 1.2 Correct the three guides and document how to keep the minimum aligned with CI. Search the current instructions for obsolete minimums and run `mise run docs:check`. The archive commit follows this one.
