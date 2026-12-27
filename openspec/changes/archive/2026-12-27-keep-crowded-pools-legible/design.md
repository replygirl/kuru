# Design

## Context

The scene places peers independently and switches to numbers based only on terminal dimensions. Distinct positions can round to the same cells. The sidebar fills the space in display order and clips event details after the sender.

## Goals / Non-Goals

Keep the existing small portraits, speaker marks and private event boundaries. Avoid any change to the actor pool or its scheduling.

## Decisions

Check the rendered footprint before painting overlapping labels and use a compact layout when needed. Reserve a bounded share of sidebar rows for recent events. Put a missed draft's outcome before the sender so clipping preserves it. Keep the existing route to the roster.

## Risks / Trade-offs

A compact scene carries less spatial information. Keep real sender order and match the list when using numbers. Check ordinary and crowded sizes with completed frames.

## Operational surface

The existing interactive terminal draws the view locally. Verification uses the bundled engine on macOS arm64 with the built-in offline demo provider, a temporary project and an authored mode. There is no new listener, credential, binary requirement or deployment change.
