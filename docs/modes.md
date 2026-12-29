# Choosing and writing modes

A mode defines the parts of an agent, what they can share and who can
answer you. Press **F4** while idle to change modes. You can keep the
same model.

## What changes between modes?

| Mode | What can happen |
| --- | --- |
| Transactional Analysis | A part asks for evidence and gets a rule instead. It can ask once more for the evidence. |
| Freudian | Two parts disagree about how to keep a commitment. They can leave the question open and return to it later in the session. |
| Internal Family Systems | Members of an alliance can reply together if they each support the same wording on this turn. |
| Design workshop | Maker and Reader work independently. Only Reader can answer. |

The first three examples use built-in modes drawn from psychological
frameworks. Design workshop is a project file. You can use it as a
starting point for your own process.

## Try the workshop

Save this file as `.kuru/modes/workshop.toml` in a project directory.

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

`peering.direct` turns off direct messages here. `facing.eligible`
reserves the public reply for the reviewer. Reader has no authority
over Maker. Kuru enforces tool permissions for both parts.

From the project directory, [review what the workspace requests](configuration.md#workspace-trust).

```sh
kuru trust status
```

If you agree, launch the workshop. This approval lasts one invocation.

```sh
kuru --trust-workspace-once --provider demo --mode @workshop
```

Type `/parts` to find Maker and Reader. Use `/modes @workshop` to
inspect the rules and defaults. The offline demo uses fixed responses.
For live responses, [connect a provider](configuration.md#authentication).

## Adapt the workshop

To let either part reply, remove the `"facing.eligible"` line. Keep
`"peering.direct"` as written to preserve independent review. Restart
Kuru and review the changed file before running the mode again.

You can also [combine modes](../apps/kuru-docs/reference/authored-modes.md#combine-modes).
For example, keep the workshop’s roles and take the rules for what
each part can see from another file.
