# Design

## Context

The public turn driver accepts checked submissions from the terminal. Within the terminal, modal questions, images, login checks, direct shell submission and editor handoff can all intercept input before ordinary composer editing. Terminal background replies can arrive in ordinary key events.

## Goals / Non-Goals

Make the action shown in help match the one entering the existing handlers. Keep context changes synchronous with the view. Avoid new per-frame work, a second command dispatcher or any new execution authority.

## Decisions

- Keep a typed catalog in the terminal app with a context, public action name, default chord and aliases for each action. A second hand-written help inventory would drift as shortcuts change.
- Resolve input after terminal protocol handling and before dispatch. Preserve event kind, plain text and modifier distinctions. The existing handlers still own all conditions, including visible question pages, active exercise exit, explicit submit keys and busy shell refusal. A composer-only translation would miss these handlers.
- Offer `/help keys` through the working command registry. Reusing the local help transcript entry keeps this discoverable with no additional modal state. Adding every action to the first help page would bury existing commands.

## Risks / Trade-offs

- [A chord has several meanings] → Keep independent contexts for pickers, queued entries and modal answers. Test both sides of a transition.
- [A key is treated as permission] → Preserve the visible answer, repeat and modifier checks and keep literal input out of shortcut resolution.
- [Typing acquires expensive work] → Use a fixed catalog with lookup at keypress only. Format the full inventory on demand.

## Operational surface

The existing `/help` command gains one read-only argument. Current bindings and invocation settings are unchanged. A missing argument still displays ordinary help.
