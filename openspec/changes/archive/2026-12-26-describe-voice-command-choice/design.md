## Context

The command tree audit checks each visible positional argument's own help.
A summary on the voice command and descriptions on its choices do not
supply the missing positional help.

## Decisions

Attach the description that ships with the later interactive voice work
at the first appearance of the command. Keep the actions, values and
offline behavior unchanged.

## Operational surface

Run the locally built native CLI with `voice --help` at terminal width 80.
The built-in help path needs no device, connection, credential or account.

## Risks / Trade-offs

Check generated help at the earliest command revision. Exercise lint and
the command-tree audit with both valid and intentionally incomplete examples.
