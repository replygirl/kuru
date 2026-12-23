# Proposal

## Why

Two fixed palettes leave some terminal backgrounds and reading needs poorly
served. People need to try a style without changing their conversation or
turning a project directory into a source of personal terminal settings.

## What Changes

- Keep the existing dark default, light palette and role overrides. Add
  colorful named and high-contrast palettes at every supported color depth.
- Discover bounded TOML palettes only under the user configuration directory.
  Validate and capture their names, base themes and role values once.
- Offer automatic background matching without waiting for replies, and a
  local theme picker with reversible previews during an active turn.
- Publish the schema, controls, theme-file format and fallbacks. Test the
  checked file path, actual terminal input and output and ordinary controls.

## Capabilities

### New Capabilities

### Modified Capabilities

- `terminal-themes` gains built-in variants, live preview and automatic choice.
- `configuration-schema` extends the theme selection and captures user files.
- `command-registry` gains a local theme command and handle for the picker.

## Impact

Touch Kuru core presentation configuration, the interactive terminal and
native console boundary, their fixtures, published configuration schema,
user reference and capability specs. No provider change, added process,
stored preference, credential, network request or migration.

## Surfaces

- [x] interactive — palette choice, theme list, preview and readable feedback
- [ ] deploy — unchanged
- [x] integration — terminal background reports and configuration schema
- [ ] agent-behavior — unchanged
