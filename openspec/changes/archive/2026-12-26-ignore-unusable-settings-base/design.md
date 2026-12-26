## Context

A regular file used as the configuration home cannot contain a Kuru
selector or personal configuration. The new remembered-user lookup
interprets that as a broken selector. The default TOML probe also tries
the same impossible path.

## Decisions

Recognize a non-directory above the Kuru settings root as unavailable
for default use. Continue checking private selectors and selected
directories whenever the base can exist. Preserve explicit caller inputs.

## Operational surface

Exercise the local CLI in per-child temporary homes without opening any
provider or requiring a network, secrets or an active memory owner.

## Risks / Trade-offs

Do not catch non-directory errors across the whole selector path. A
present but damaged or redirected selector beneath an otherwise usable
root must still stop the launch. Preserve existing named-user boundaries.
