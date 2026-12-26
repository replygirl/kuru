# Proposal

## Why

The parser offers Anthropic in the four shell completions and the manual’s choice list. The prose above the list and the expected provider lists in the CLI tests still describe the three original built-ins.

## What Changes

- Name Anthropic and distinguish the OpenAI API from ChatGPT in the provider help in `apps/kuru-tui/src/cli.rs`, which also generates the installed manual.
- Match the expected words in `apps/kuru-tui/tests/cli.rs` and `apps/kuru-tui/tests/support/provider_sections.rs` to those four built-ins.

## Impact

CLI readers see the same options in the short description, option list, completions and error guidance. Routing, parsing and credential selection stay unchanged.

## Surfaces

- [ ] interactive
- [ ] deploy
- [ ] integration
- [ ] agent-behavior
