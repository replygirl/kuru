# Design

## Context

A harness can switch sessions. Its provider work runs on actor tasks, and its tool receipts settle through one projection even after interrupted turns. Completed journal reuse returns before fresh work. Usage data lacks timings and the tracing ring loses older samples.

## Goals / Non-Goals

Scope totals to one harness lifetime, including session switches. The proposal defines excluded work. Counters carry no strings from the operation being measured.

## Decisions

- Keep a shared, bounded map keyed by two enums and copy snapshots before formatting. A global collector would mix simultaneous harnesses. Reconstructing totals from retained records would omit work or require new durable writes.
- Measure admitted turns and settled receipts at existing runtime boundaries. Count logical completions separately from actual retry sends. The latter report a typed outcome through the provider sink without emitting a stream event that would advance the silence window. A scheduled delay alone cannot prove dispatch.
- Use one monotonic elapsed interval per operation. A dropped operation can retain its interrupted outcome even if cleanup later refuses replay. Concurrent operations overlap by design. New timing data never controls execution.
- Render on demand in the terminal app. Emit the optional final report independently on stderr so JSON and streaming consumers can continue reading the same stdout documents.

## Risks / Trade-offs

- [Duplicate accounting on replay] → start only after the reuse decision and count each tool where its unique receipt settles.
- [Untrusted labels] → expose only enum-derived names and statuses with numeric totals. Test real marked payloads and schema rejection.
- [Slow observers] → never hold a metrics lock across work, output or an await. No receiver or periodic writer is required.

## Operational surface

The existing terminal and runtime-owning CLI commands read a process-local snapshot. No process, port, network connection, secret, binary, storage requirement or supported architecture changes. A TUI snapshot can be read without acquiring the active conversation's driver.

## Integration contract

The app owns the version 1 JSON report. Its scope identifies a single harness and each row carries a fixed name and outcome, a positive count and a nonnegative sum of milliseconds. Missing combinations mean zero. The published schema rejects extra fields, identifiers and unrecognized statuses. Local fixtures validate complete reports independently of the existing Run output and debug records.
