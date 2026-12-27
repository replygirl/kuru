# Tasks

## 1. Preserve Windows reservations

- [x] 1.1 Add a Windows regression for differently cased missing paths that fails under the original prefix check and passes with ordinal comparison. Include a named user's enclosing tree, future configuration directory and unrelated names. Compile for both Windows targets and record native execution separately.
- [x] 1.2 Apply the checked comparison only below the retained ancestor on Windows. Verify formatting, the existing directory exclusion tests and both Windows target lints.
