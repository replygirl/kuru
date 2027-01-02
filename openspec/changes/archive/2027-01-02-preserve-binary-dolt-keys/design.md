# Design

## Context

An existing v1 project can store non-UTF-8 keys and message namespaces.
Dolt 2.9.1 rejects LEFT and RIGHT on such values during a scan, before
a filter can discard unrelated rows. A binary cast still triggers text
decoding. The ledger range scan already compares bytes but its old
comparison query has the same problem.

## Decisions

Use the existing exclusive upper bound for an exact byte prefix on
VARBINARY, including message and summary inventory and transfer addresses.
Match fixed suffixes as literal binary patterns, or compare hex digits when
the suffix is supplied at runtime. Keep the key order, page boundaries,
migration transaction and receipt definitions unchanged. Decode only
selected records and retain existing refusal of malformed owners.

For the ledger keep the historical SQL as a query-plan control. Check
arbitrary byte keys against a separate full-scan prefix comparison and
the sorted in-memory keys. Do not alter production ledger queries.

## Risks / Trade-offs

Case changes, partial keys and trailing bytes could select an unintended
record. Test exact matches alongside unrelated binary rows. Prefix ranges
share the ledger's rule for carries. A selected corrupt row must still
fail its identity checks.

## Operational surface

These are local reads of the existing private engine. The build and
runtime use the same verified binary on each target.

## Integration contract

Dolt receives VARBINARY bounds as byte parameters. Only the suffix test
needs to inspect the end of a key. The SQL shape must work with the
v1 upgrade path and with current live and historical inventories.
