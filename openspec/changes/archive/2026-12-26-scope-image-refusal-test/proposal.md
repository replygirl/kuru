# Proposal

## Why

The image refusal test puts two imports before the managed memory scope. The suite checks that the entire body is enclosed, including setup. The new X11 fixture also has its own setup timeout, which the delivery test incorrectly attributes to the secret store. On Windows the image picker shows the path field while the terminal test waits for the main composer.

## What Changes

- Move the local imports inside the closing scope of `a_message_refused_before_recording_returns_with_its_images` in `apps/kuru-tui/src/ui/runtime_tests.rs`.

- Check the separate Linux setup step limits by name in `packages/kuru-delivery/tests/release_workflow.rs`.

- Wait for the actual input position during image selection and removal in `apps/kuru-tui/tests/support/accounts/images.rs`.

## Impact

This keeps the workspace fixture guard intact and preserves the test of failed admission, image recovery and retry.

## Surfaces

- [ ] interactive
- [ ] deploy
- [ ] integration
- [ ] agent-behavior
