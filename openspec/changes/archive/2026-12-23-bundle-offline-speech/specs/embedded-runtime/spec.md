## ADDED Requirements

### Requirement: Verified speech model in every installed executable

Every ordinary Kuru executable SHALL contain the pinned, verified speech model, local speech engines and their notices. The build SHALL require the exact verified object even with no online service configured. Build preparation SHALL support a local offline import, and runtime SHALL NOT download speech assets.

#### Scenario: Invalid build input

- **WHEN** the speech object is absent, linked unsafely, truncated or changed
- **THEN** the build refuses to embed it and identifies the preparation task

#### Scenario: Offline installation and update

- **WHEN** a packaged application is installed or updated in a clean environment
- **THEN** the installed voice check can exercise its embedded model with no external model or download
