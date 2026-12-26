# Proposal

## Why

A remembered model choice follows the current project, yet an untracked local file can override it on the next launch. People currently have to edit the correct TOML layer by hand to pin that choice or undo an inherited effort.

## What Changes

Add `kuru config set` for mode, model and effort. Write the local layer by default, accept an explicit project target, and report the actual file and higher-precedence sources. Provide a distinct representation for provider-default effort. Use the same validated edit path for a subsequent interactive change.

## Capabilities

### Modified Capabilities

- `configuration-schema` — distinguish an inherited effort from an explicit provider default and every literal name.
- `chat-harness` — check and publish one configuration choice without starting memory or granting authority.

## Impact

Core configuration, schema and source planning, TUI CLI commands, Git exclusion handling and documentation. No private-store migration or change to the file tool's protected paths.

## Surfaces

- [x] interactive — explicit terminal command
- [x] integration — Git tracked-file and private exclude checks
