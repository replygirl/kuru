## ADDED Requirements

### Requirement: Native npm acceptance before release

Native CI and staged acceptance SHALL install the script-free npm launcher and matching platform package through an isolated local registry on every supported target. Each host MUST verify the installed executable against the selected release bytes, run a cold offline conversation, observe an interactive terminal frame and check exit status. A failure during staged acceptance MUST prevent publication.

#### Scenario: Native installation and offline startup

- **WHEN** a supported host installs a local candidate with the pinned npm client and lifecycle scripts disabled
- **THEN** it downloads only the launcher and its matching carrier, verifies the installed image, and runs the terminal and command checks with the test registry stopped and no provider credentials

#### Scenario: Candidate discrepancy

- **WHEN** the launcher selects a mismatched version, a target is absent, the candidate bytes differ or the native checks fail
- **THEN** the native check fails before promotion and preserves the original candidate and the previous release

#### Scenario: Existing acceptance routes

- **WHEN** native npm acceptance joins the ordinary installation and release jobs
- **THEN** native signing checks, earlier release upgrade checks, Homebrew acceptance and the staged Windows mise install remain required on their respective hosts
