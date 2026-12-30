## MODIFIED Requirements

### Requirement: Accurate shell-support installation guidance

Installation documentation SHALL name the supported completion shells, stable Unix `share/man/man1/kuru.1` location, direct-install versioned support directory, and stock-shell activation commands using the fixed installed executable's pure generator rather than a profile path pinned to one versioned support directory, without modifying a user's profile automatically.

#### Scenario: Choose shell support during installation
- **WHEN** a person follows installation guidance for a supported shell
- **THEN** It SHALL show one-time MANPATH setup for ordinary `man kuru`, distinguish shipped assets from activated completions, say that a running shell needs a reload after a settled update, and avoid promising synchronized activation during an unresolved replacement.
- **AND** Older already-published updaters can upgrade the compatible core binary but cannot retroactively install a new support envelope; rerunning the current verified installer or using the new binary's pure output commands SHALL provide a concrete repair path. Homebrew tap/formula installation SHALL be documented only when the separate P24b integration is actually delivered.

#### Scenario: Direct installer completed
- **WHEN** a user has installed Kuru into an explicit directory
- **THEN** the docs show how each stock shell and Unix man use pure output from the fixed installed executable, and separately where the exact versioned files live, without assuming an edited profile or leaving a persistent path pinned to an obsolete version.

#### Scenario: Legacy updater completed
- **WHEN** an older client upgraded only the unchanged executable archive
- **THEN** the docs show how to rerun the current installer to obtain managed support or generate and place matching user-managed shell/man bytes with the newly installed binary, without claiming that the older updater installed them.

#### Scenario: Update across a release size change
- **WHEN** a user with a direct installation through v0.13.1 wants a core above the old 128 MiB download or expansion limit
- **THEN** both installation guides SHALL show the verified v0.14.0 intermediate command, the final target command and the current bootstrap alternative for the same installation directory.
- **AND** package-manager installations SHALL retain their manager-specific upgrade instructions.
