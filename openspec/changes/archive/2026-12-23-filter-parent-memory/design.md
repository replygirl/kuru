# Design

## Context

An inherited note used to be eligible by namespace and role. A note can now carry origin, awareness and transfer state that is meaningful only in its source project. A phase may also grant an address in personal memory, independently of the equivalent project location.

## Decisions

Apply the same project-source checks during capture and during projection. Select the newest unclassified notes at the parent, keeping the established role check, layout, snapshot and omission accounting. Do not borrow the child's awareness rules or session slots. Keep the existing explicit grant for project summaries and named stores.

## Integration contract

The memory facade owns the local and private service dispatch for an existing bounded notes request with no item selector. Parent inspection uses that read-only request on the retained revision. Human inspection keeps its full rows.

## Risks / Trade-offs

An older eligible note can enter the window when recent classified entries are withheld. The omission count should describe the eligible history alone. Malformed ordinary note roles still make that parent unavailable.
