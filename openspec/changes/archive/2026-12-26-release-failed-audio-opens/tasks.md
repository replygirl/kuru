# Tasks

## 1. Failed opens

- [x] 1.1 Reproduce capture and playback retention by forcing the actual native initialization error and observing ownership after the failed call.
- [x] 1.2 Make the stream own the PCM and cursor and verify the regression, live null callbacks, cancellation and reopen behavior.

## 2. Contract

- [x] 2.1 Document the permission and silence boundary and verify with failure and quiet-input tests plus the docs checks.
- [x] 2.2 Check all-feature host and Windows lint and host type checking to keep optional audio paths covered.
