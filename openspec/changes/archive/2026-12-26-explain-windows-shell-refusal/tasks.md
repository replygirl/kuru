# Tasks

## 1. Explain the failed request

- [x] 1.1 Compare the actual unavailable-launch reason with the review using the existing real job fixture. Reproduce the missing reason before changing the implementation and verify the review after it.
- [x] 1.2 Make Windows refusal explicit at description and launch. Verify direct, background and single-use assertions, including the no-effect path.

## 2. Preserve scope

- [x] 2.1 Record the actual Windows host probe outcomes and explain the limits in guidance. Verify with documentation checks.
- [x] 2.2 Check the shared review in a native terminal and run targeted static checks. Record platform-specific consequences and any pending CI.
