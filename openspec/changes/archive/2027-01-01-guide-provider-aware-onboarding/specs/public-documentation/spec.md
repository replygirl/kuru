# Spec Delta

## ADDED Requirements

### Requirement: Live first conversation

The homepage and README SHALL lead into one getting-started path at the established first-conversation route. The guide MUST take a new reader through installation, sign-in, a self-contained live prompt, reply inspection and returning to the session. The credential-free demo MUST remain available as an explicit offline check.

#### Scenario: Start with the built-in defaults

- **WHEN** a reader with a ChatGPT subscription follows the default route in a fresh project
- **THEN** the guide uses native Kuru login and a plain launch without requiring config, model selection, tools or special project files
- **AND** it distinguishes terminal commands from input inside Kuru and explains what to expect from live requests and local history

#### Scenario: Explore offline

- **WHEN** a reader explicitly wants a check without credentials
- **THEN** they can exercise the interface without a live call and learn why the demo cannot answer a project question

### Requirement: Linked documentation examples

The site SHALL offer keyboard and pointer controls for installation method, provider and configuration scope where applicable. Selections MUST independently update the relevant examples and copy targets across guide navigation in a tab. Only documentation preferences may be stored. Readers MUST be able to inspect the current choices and restore the defaults.

#### Scenario: Follow another provider

- **WHEN** a reader selects npm and Anthropic, navigates to session examples and chooses local settings
- **THEN** the installation and update commands use npm, the provider guidance names the environment variable and model discovery, and the unsaved launch, resume and scripted commands retain the explicit provider and model
- **AND** the scope guidance identifies the untracked project-root file and shows the selected provider's settings without asking for credentials

#### Scenario: Choose a valid scope

- **WHEN** a reader switches among user, project and local configuration
- **THEN** the path, instructions, applicable trust and sharing guidance and supported save commands reflect the chosen scope
- **AND** guidance for settings with more limited scope never offers an invalid target

#### Scenario: Read without stored preferences

- **WHEN** a reader opens a direct link, disables scripts or blocks browser storage
- **THEN** the relevant instructions remain available and usable, including the prerequisites for named Chat Completions connections
- **AND** static output, search and machine-readable guides retain the essential alternatives
