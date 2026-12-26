## ADDED Requirements

### Requirement: Retained user guidance

An ordinary launch SHALL capture at most one complete UTF-8 `AGENTS.md` from the environment-selected Kuru configuration directory, up to 256 KiB independently of project budgets. It MUST apply checked regular-file reads, allow a user file link only after establishing the resolved target independently, report omissions with a bounded notice, and interpret the content as text without imports. Every request carrying project guidance SHALL retain the same user bytes in a separately labelled section before all project sources. More local project guidance takes precedence over that section, and conversation instructions retain precedence over both.

#### Scenario: Guidance survives prompt extension
- **WHEN** the file changes after an interactive or headless launch and a skill or nested project source is added to the prompt
- **THEN** the same captured user guidance appears first and the new source retains its original authority.

#### Scenario: Optional file cannot be used
- **WHEN** a present user instruction file exceeds the cap, has invalid encoding or cannot be checked
- **THEN** the user sees an omission notice and no partial content is sent.

#### Scenario: User shares one guidance file
- **WHEN** the user file names a checked independent regular file through a link
- **THEN** its content is captured once while links in repository sources remain refused.
