<script setup>
import { withBase } from "vitepress";
</script>

# Write a mode

A mode file defines a cast and the rules its members use to work together.
Try the design workshop with a small decision. The maker
suggests an experiment. The reader looks for risks and gives the public
reply. Turn budgets, tools and access to private memories still come from Kuru.

## Try the workshop

<a :href="withBase('/workshop.toml')" download>Download the workshop file</a>
or copy the example below. Save this UTF-8 file as `.kuru/modes/workshop.toml` in the project.

```toml
version = 1
id = "workshop"
title = "Design workshop"

[[parts]]
id = "maker"
name = "Maker"
role = "builder"
instruction = "Suggest the smallest change that could test the idea."

[[parts]]
id = "reader"
name = "Reader"
role = "reviewer"
instruction = "Trace the user's experience and ask what could go wrong."

[statements]
"peering.direct" = { none = true }
"facing.eligible" = { value = { only = [{ role = "reviewer" }] } }
```

Read the file and run `kuru trust status` to review what the project wants to use. If you approve it, inspect the resolved mode.

```sh
kuru --trust-workspace-once modes @workshop
```

<!-- @include: ../guide/everyday-use.md#launch-options -->

Try a live turn after checking the project is still the one you reviewed. One-time approval covers only the current invocation.

<!-- kuru-provider -->

```sh
kuru --trust-workspace-once --mode @workshop run "How could we test a mobile navigation menu?"
```

A change to a project file can require fresh review even after persistent approval.

Use `kuru modes` or `/modes` to list choices, source paths and load errors.
Pass `@workshop` to either command for the resolved declaration, defaults
and version. In the terminal, press **F4** and search by title, or enter
`/mode @workshop`. A diamond marks a file-backed mode. To make it the default
in a configuration file set `mode = "@workshop"`.

## Files and identifiers

To use a mode across projects, put it in `kuru/modes` under your user
configuration directory (for example `$XDG_CONFIG_HOME/kuru/modes`).
Keep that directory outside the workspace. The project directory is
`.kuru/modes` at the selected project root. Kuru reads each directory once
at launch. Use regular files, with up to 32 definitions and 1 MiB per
directory, and at most 256 KiB per file. Use a short lowercase filename
with a `.toml` suffix. The stem may contain up to 64 letters, digits and
single internal hyphens. Unsafe or over-limit files are omitted with a notice.

The [version 1 schema](/mode.v1.schema.json) describes the parsed TOML.
Kuru also checks byte lengths, identifiers, all referenced roles and policy
rules. Unknown fields are errors.

- Set `version = 1`. Give the mode a title and an ID of up to 15 characters.
  Built-in names are reserved. The `@` prefix belongs only in selectors.
- List the parts in their initial order. Each needs a unique ID of up to
  32 characters, a distinct name, a role and an instruction. Both mode and
  part IDs start with a lowercase ASCII letter and use lowercase ASCII
  letters, digits and hyphens. The maker's stable ID is `workshop.maker`.
- Write a tendency of at most 8,192 bytes. Kuru puts its full equal-peer
  and safety instructions first. Repeating or imitating this text cannot
  replace it. Only a unit explicitly declared without a voice may leave the
  instruction empty.
- A part may specify a `model` table with a model ID and optional effort for
  the subscription provider. Use the fields `model.model` and `model.effort`.
  User choices for a part take precedence. A file cannot grant permissions,
  change providers or raise budgets.

## Choose a policy

Inspect a built-in with `kuru modes ifs` to see the available statements
and their typed values. Use a quoted statement name in `[statements]`.
The workshop explicitly disables direct peering with `none = true` and
sets a facing rule using `value`. Only the reviewer can speak publicly.
Omitting a choice leaves it to the named default. For instance, the
workshop inherits `peer_choice` for `facing.dynamic`.

Provide exactly one of `none = true`, `value` or `json` per statement.
The last form takes a JSON string for values that TOML cannot represent.
Use `parts` for the roster and give each model choice a single source.
An optional `version_label` identifies your revision. Under `[claims]`,
a statement can name its sources, explain a disputed interpretation and
record a departure with its rule and reason. Inspection reports those notes
separately from the instructions sent to parts.

## Combine modes

Suppose you want to use the workshop cast with different rules for what
each member can read. Keep `workshop.toml` and save the following two
files beside it. First give the visibility rules a name in `limits.toml`.

```toml
version = 1
id = "limits"
title = "Quiet"
partial = true

[statements]
"visibility.history" = { none = true }
"visibility.notes" = { value = true }
"visibility.transcript" = { value = true }
"visibility.withhold" = { none = true }
```

A partial file supplies policies for use in a combination. It must state
every choice on the axes it supplies. You can inspect it with
`kuru modes @limits`. Selecting it alone reports the missing policies.

Now save `combined.toml`.

```toml
version = 1
id = "combined"
title = "Joint workshop"

[[composition.members]]
mode = "@workshop"
axes = ["roles", "peering", "flow", "facing", "visibility", "memory"]
parts = "own"

[[composition.members]]
mode = "@limits"
axes = ["visibility"]

[composition.governs]
visibility = "@limits"
```

Review the files again and inspect `kuru --trust-workspace-once modes @combined`.
Both members supply visibility, so `governs` names the winner. Only
`@workshop` supplies parts. The new cast has its own memory. Try it with
**F4** or `/mode @combined` and switch back with `/mode @workshop`.

- List two to eight distinct members. Use a built-in name or an exact
  `@ID`. A member cannot itself be a combination.
- Cover all six axes shown above. List each axis at most once per member.
  Give every overlap an explicit governor. File order arranges the parts
  in the cast and never breaks a policy tie.
- Each member supplying `roles` must choose `parts = "own"` for independent
  membership and notes or `parts = "existing"` to use its current cast
  and read and write the same memories as it does alone. Omit `parts` on
  a member that only supplies other policies. A partial member cannot
  borrow an existing cast.
- Put individual exceptions in `[composition.visibility]`. For example,
  `"workshop.reader" = "@workshop"` selects the workshop visibility rules
  for that part. The chosen member must contribute visibility.
- Distinct parts can share a role. Qualify an ambiguous role with its
  member, such as `@workshop:reviewer`. Identity collisions, missing role
  coverage and incompatible storage rules prevent selection.

A session records the resolved combination. If a member goes missing or
the combination changes, restore the reviewed definitions to resume.
Use a fresh session to try a changed combination.

## Change a mode or recover a session

Moving the file or editing a name, role or instruction preserves memory
when the IDs stay the same. Reopen to use the new wording. If another
launch has already applied a different definition, the older session stops
before its next turn and asks you to reopen. The older launch cannot switch
back to that mode or resume one of its sessions either, so the newer
definition stays. If you start in another mode, Kuru applies your edited file
when you switch to its mode, unless another launch has changed it first.

Removing a part archives it with its notes. Restoring its ID restores the
same part. An unrelated edit leaves dream additions and retirements in
place. Undoing a dream restores membership with the current wording.

An edit can also withdraw a relationship kind or tighten its member limits.
Links that no longer fit are paused with their histories. They take no part
in the conversation and return when a later edit admits them again.

Changing the mode ID starts a separate history. If two definitions disagree
on one ID, neither wins by directory order. Resolve the conflict and reopen.
For an invalid or missing file you can still list sessions, inspect the
problem with `kuru modes @workshop` and use `kuru sessions export SESSION_ID`.
Restore the file to continue that session. The interactive prompt offers a
fresh session in an available mode or a clean exit. Headless turns fail
without sending a request under another identity.
