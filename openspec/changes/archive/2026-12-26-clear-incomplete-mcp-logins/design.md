## Context

Older overlapping Windows credential calls could restore part of a deleted
login. A stable native manifest names a generation and a bounded list of
chunk accounts. A strict read correctly refuses partial credentials, but
feeding that same read into explicit logout prevents it clearing the
remaining items. No token bytes can be sent from a partial login.

## Decisions

Keep ordinary reads strict. Only the explicit MCP logout operation can
settle an incomplete current login using the exact stable manifest. Keep
the existing alias lease, generation checks and committed-delete recovery.
Report an invalid local credential separately from remote revocation.
Distinguish missing items from generation changes in native errors.

## Integration contract

Use Kuru's existing vault and the platform's fixed native service. No
enumeration, alternate accounts, provider access, storage format change
or plaintext fallback. Exercise isolated fake records only. A generation
change, a different native owner or an invalid manifest supplies no
deletion authority.

## Risks / Trade-offs

After loss of the manifest, the random generation is unknown. Document
revocation through the provider for these older grants. Never look up
unrelated entries or report remote success without a revocation attempt.
