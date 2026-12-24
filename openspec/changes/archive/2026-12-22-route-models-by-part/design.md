# Design

## Context

The project snapshot already distinguishes file layers, saved choices and
managed constraints. The actor builds requests from a single selected model
and an operation-scoped identity. Every invocation has a ledger admission,
observations and settlement. The terminal reads the session estimate on
refresh. Additional grouping belongs on the explicit cost path.

## Goals / Non-Goals

Keep provider selection and permission authority unchanged. Individual
routing supplies data to a checked invocation on the current subscription
route. This change does not select a deliberation tier, shortlist actors,
add fallback chains or let provider output edit a preference.

## Decisions

- Bind saved preferences to mode and stable ID. Resolve configured names
  against current membership and preserve the order of the existing
  configuration layers. Resolving all names once during parsing would leak
  retired choices or ignore a new active holder. Preserve managed limits
  on the resolved configuration so interactive and declared selections
  cannot bypass the startup check.
- Resolve at the actor boundary before computing metadata and budgets.
  A change to the connector alone would retain the wrong context limit and
  price. Keep catalog reads shared and conflict checks advisory for older
  settings. Send no fallback request on a refusal. Use a targeted, bounded
  description of the effective choice and origin.
- Time individual provider attempts with the async clock immediately
  around bounded completion. A timer around the actor includes permit and
  history waits and double counts compaction. Settle times together with
  the existing outcome, including exact private recovery proof. Keep newer
  fields optional for earlier records. Advance the usage validation stem
  so the next open validates earlier rows with the revised decoder. A new table or mutable total would
  add migration and recovery paths without improving accuracy.
- Fold per-actor totals only on demand. Reuse the session fold and price
  logic over the same ordered record pages so a late receipt cannot count
  differently between totals and rows. Report stable archived identities
  even when a display name is unavailable. The live dock can continue
  using its existing small response.
- Extend the current two pickers and commands with a part argument and a
  clear action. A separate settings panel would duplicate catalog state
  and launch semantics. Keep ordinary command forms unchanged.

## Risks / Trade-offs

- [Choice conflicts across layers] → Test a name and stable ID for the same
  actor, mode changes, retirement, relaunch and explicit overrides.
- [A partial ledger settlement looks complete] → Distinguish absent timing
  from zero and compare the full timed evidence during idempotent retry.
- [Retired names in pre-screening stores] → Preserve P2-41's rule that
  refuses new dream proposals imitating an existing label, including an
  archived label. Exercise reuse against an already persisted membership
  and separately verify a screened addition, retirement and undo.
- [Unsupported effort hides a usable session] → Warn at open, refuse new
  conflicting choices and retain unknown models and capabilities verbatim.
- [Provider costs are misread] → Keep missing prices and unapplied terms
  visible and label subscription estimates as API-equivalent.
- [A stale owner accepts incompatible ledger data] → Advance the private
  protocol and enforce the repository's versioned wire pin.

## Integration contract

New invocation metadata and actor aggregates cross the checked private
memory service. The projection contains usage facts only. Credentials,
prompt text, reasoning and tool payloads remain outside the ledger.
Scripted providers prove the exact selections and failure boundaries
without live sign-in.

## Operational surface

Existing project preferences, terminal commands and documentation carry
the choices. No new environment variable is required. Validate practical
narrow and wide PTY frames using isolated projects and the existing
native fixture support.
