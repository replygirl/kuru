# Proposal

## Why

ConPTY showed the expected clipboard draft and toolbar but the helper required an empty placeholder. An Ubuntu status message wrapped at the end of the absolute configuration path and the test missed the second line.

## What Changes

- Check each input and cursor in `apps/kuru-tui/tests/support/conversation/clipboard.rs`, including the empty image path and the retained prompt.
- Check the individual words of the precedence notice on the completed screen in `apps/kuru-tui/tests/terminal.rs`, keeping the file and live session assertions.

## Impact

Exercise the same reviewed pixels, file contents and live choices with the existing test deadlines and real terminal drivers.

## Surfaces

- [ ] interactive
- [ ] deploy
- [ ] integration
- [ ] agent-behavior
