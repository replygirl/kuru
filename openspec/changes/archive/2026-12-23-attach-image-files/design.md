# Design

## Context

Prepared image sets are immutable after admission and the runtime already separates local and relay authority. The existing file worker retains the approved directory and rechecks physical permission targets.

## Goals / Non-Goals

Add local file selection in the terminal and explicit Run. Preserve ordinary prompts, bounded history, command and shell behavior, destination approval and cancellation. Clipboard mechanics and model-selected images do not belong to this step.

## Decisions

- Authorize each file through ToolHost before the bounded read. An app-level read would lose native guard, rule and private-state checks.
- Keep prepared pixels local to the draft and pass them alongside the terminal ticket. Encoding them into prompt text would let a relay reconstruct them and would bloat control events.
- Prepare headless files before looking up an explicit retry. A path alone cannot prove that the selected image still matches the original.
- Report input refusals on the existing pre-dispatch error surface and reductions separately from stdout. A new stream event would require existing consumers to change.

## Risks / Trade-offs

- Mixed command and attachment input → require a plain local prompt and preserve unfinished choices when a selection fails.
- A pasted carriage return on a native Windows console → commit path selection with a dedicated key.
- Resource pressure → decode serially, check extent before allocation and retain only bounded prepared data.
- Session change or withdrawn ticket → drop unconsumed authority and never send a replacement implicitly.

## Integration contract

Local selection authorizes exactly one physical file-read target and captures a bounded regular file. The common prepared set passes to the existing typed runtime submission and subscription encoder. Human selections never become model tool calls.

## Operational surface

The idle terminal panel accepts a project path and supports removal and cancellation. Explicit Run accepts repeated image options. Real terminal and headless checks use synthetic images, a local issuer, an isolated project and hosted-request fixtures. No personal account or real outbound model traffic is used.
