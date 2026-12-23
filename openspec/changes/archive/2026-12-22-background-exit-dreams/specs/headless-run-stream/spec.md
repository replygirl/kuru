# Spec Delta

## MODIFIED Requirements

### Requirement: Output-independent owned settlement

Stdout writing MUST NOT prevent polling the controlled turn or cancellation. One bounded stdout-only writer MAY remain blocked until process termination but MUST hold no runtime authority. Interruption SHALL await the same admitted work plus foreground harness, memory, diagnostic and lease cleanup. Success SHALL await acknowledged output. A handed-off dream SHALL retain an independent driver and no command pipes.

#### Scenario: Held reader and SIGINT
- **WHEN** an admitted effect or completed answer is followed by a stdout reader that stops draining and SIGINT
- **THEN** cancellation and owned cleanup proceed independently, exit 130 preserves any accepted completion and exact retry returns that completion without replay.

#### Scenario: Interrupted default exit dream
- **WHEN** SIGINT reaches a completed Run during foreground cleanup or exit dream handoff
- **THEN** cancellation prevents new work or cancels a still-owned handoff and awaits cleanup before exit 130. The completed journal remains unchanged. Once the foreground returns, the announced cancel command targets the independent dream.

#### Scenario: Broken output after effect
- **WHEN** stdout closes after admitted work
- **THEN** the same operation settles, owned cleanup completes before exit 141 and no ambiguous tool or provider work is replayed.

#### Scenario: Typed refusal and provider failure
- **WHEN** input mismatch, overall permission denial, provider failure or cleanup uncertainty occurs
- **THEN** public status and exits follow exact typed evidence. No-effect rejection uses 2, overall typed denial 3 and other unresolved or cleanup failure 1. A nonfatal denied tool can complete with exit 0. Raw errors stay out of JSONL and no substring classifier fabricates a no-effect result.

#### Scenario: Terminal delivery
- **WHEN** Run reaches its terminal result
- **THEN** exactly one terminal record is attempted only when writable. Documentation describes absent or partial terminal delivery on held or broken output without promising replay. The exit dream notice stays off stdout.
