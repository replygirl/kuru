# Design

## Context

Interactive launches already discover a personal configuration directory. Checked personal settings can select how an action is entered. Workspace settings, extra configuration layers and private storage may never choose how to grant an approval. The active view also survives checkout changes and temporary handoff to an editor.

## Goals / Non-Goals

Let a person use another keyboard, retain normal text entry and discover the exact active keys before deciding. Continue to use the existing permission, instruction and submission handlers. Preserve the existing terminal startup when the file is absent. Keep Ctrl+C available everywhere. This change handles the full-screen interface. Plain-mode number entry follows separately.

## Decisions

- Resolve the personal file once before interactive startup with checked, bounded reads. Carry that immutable choice across session changes. Ignore workspace and command-line files as keybinding sources. Reading on every keypress or reconnect would add latency and permit a pending decision to change meaning.
- Use TOML sections and nonempty arrays of named chords from the typed action catalog. A replacement sets all keys for that action. Validate collisions against active actions including defaults and reject unavailable gestures or an unprotected explicit submit. Keep regular typing and a path to every answer. Freeform key macros would introduce authority beyond the existing handlers.
- Keep display labels with the loaded keys, render prompts from actual choices and withhold actions when a choice did not fit. Keep diagnostics bounded and identify the source file and offending entry. Include the schema and an example in the same validation as this inventory. Replacing key names in rendered text could change private drafts and user content.
- Add `/keybindings` as an idle, local command. Create the file only on this request, without overwriting an existing file. Reuse the approved editor selection and terminal suspension. Resume with the same keys and make the required restart clear. A separate editor launcher would duplicate process ownership and restoration logic.

## Risks / Trade-offs

- [A changed shortcut collides across contexts] → Verify the catalog against active overlays and supply conflict diagnostics naming both owners. Preserve documented modal precedence for shared defaults.
- [An unseen key authorizes access] → Gate positive decisions on completed display of the current choices. Keep literal input, releases, repeats and approval scope distinct.
- [A malformed file interferes with automation] → Limit inspection to interactive launches. Report errors before terminal takeover and retain noninteractive commands.

## Operational surface

The user can edit `keybindings.toml` in their Kuru configuration directory. The file affects the next interactive launch. No network, runtime authority, database or wire changes.

## Integration contract

The terminal owns the personal TOML grammar. The published `keybindings.v1.schema.json` defines a closed map of sections, action names and arrays of named keys. Test the example and generated default file against that schema and the terminal parser. Conflicts across active contexts, platform-specific submit safety and file provenance are checked locally. The existing editor handoff receives one filename in the checked personal configuration directory, with no user text or shell script in the arguments.
