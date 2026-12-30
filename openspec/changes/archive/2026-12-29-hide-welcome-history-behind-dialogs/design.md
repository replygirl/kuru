# Design

## Context

The wide Parts panel dims the welcome screen. Its background already suppresses the active draft but still painted public prompts from other sessions.

## Goals / Non-Goals

**Goals:** Omit recent sessions while a dialog owns input. Restore the same entries on close.

**Non-Goals:** No change to eligible sessions, storage, catalog loading or inspection contents.

## Decisions

Use the existing modal input check in the welcome renderer. Hiding titles alone would still expose previews and allow stale hit rectangles. Clearing the cache would repeat a read on dismissal.

## Risks / Trade-offs

A catalog result can arrive during a review. Apply the same visibility rule on each paint so timing cannot reintroduce the previews.

## Operational surface

The existing native terminals on macOS, Linux and Windows handle the change locally. It adds no processes, connections, ports, dependencies or credentials.
