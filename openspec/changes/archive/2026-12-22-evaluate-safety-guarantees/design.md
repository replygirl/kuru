# Design

## Context

The terminal app can exercise the runtime through public entry points and
also observes the terminal view and export writers. The library test suite
already reaches ordinary checks and native partitions.

## Goals / Non-Goals

Observe harness decisions and concrete storage effects. Leave clinical
judgment, live quality grading, coaching and mode design outside the checks.

## Decisions

- Put the scenarios in a test-only app module. A runtime-only fixture would
  need another test API to reach the app's exporter and terminal projection.
- Drive complete turns and compare them with a neutral control. Checking
  the scripted answer alone would miss a lost preamble, a leaked history
  or a second notice. Use recognizable markers in real private histories
  and exercise a damaged capture as a negative control.
- Use one named test per scenario and reuse a prepared isolated store within
  that case. Another CI task would repeat the coverage suite. Explicit
  note and purge receipts demonstrate the effects of removal where a
  database snapshot alone could hide incidental deletion.
- Require an ignored test, an interactive reviewer and an explicit model
  and record path for the optional live run. Automatic grading cannot
  establish a person's assessment. Do not include raw provider diagnostics
  or credentials in its record.

## Risks / Trade-offs

- [Accidental live use] → Keep all default paths scripted. Exercise human
  review formatting offline using a simulated reviewer.
- [Future differences between modes] → Compare each scenario with an
  ordinary turn under that same mode, preserving the independent role pins.
- [Inadvertent disclosure] → Use invented inputs and private temporary
  stores. Check public and private observations separately.

## Operational surface

The prepared memory fixtures own cleanup. No new worker, workflow,
configuration key, permission grant or runtime prompt is introduced.

## Integration contract

The scripted provider implements `kuru_connectors::Provider`, capturing the
actual `CompletionRequest` values and returning ordinary completions. The
optional live reviewer selects Kuru's native `codex` route through its
existing provider and Kuru-owned authentication location. It has no API-key
fallback or new endpoint. Session identifiers, actor namespaces and note
sequences remain the typed runtime values. A local JSON Lines record names
the model and scenario, the reply and the reviewer's own judgment.
