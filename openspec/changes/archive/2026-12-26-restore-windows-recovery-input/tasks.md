# Tasks

## 1. Restore the hidden recovery prompt's console

- [x] 1.1 Tighten the failing ConPTY regression to identify the refusal and cancellation, check hidden input, and keep the independent comparison of exact modes with and without redirected standard output.
- [x] 1.2 Retain the caller's Windows console before entering raw input and restore it through completion and errors. Check the application, platform guard and fixture together under Windows target lint.
- [x] 1.3 Run the focused Unix PTY tests to check the shared reader's recovery and first-use confirmation paths.
