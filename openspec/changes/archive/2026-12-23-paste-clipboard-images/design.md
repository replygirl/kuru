# Design

## Context

Terminal paste events contain text. The existing image panel already retains an ordered, checked set of pixels with draft-only labels. Clipboard reads and native representation details belong below that UI.

## Goals / Non-Goals

Reuse local attachment delivery unchanged. Preserve the closed file formats, target-specific dependencies, review gestures and cancellation boundary. The installed application has no helper program, detached monitor, clipboard history or background polling.

## Decisions

Use a panel-local F2 press. A text paste cannot prove intent to upload an image and can arrive as ordinary keys on Windows. Capture once on a blocking worker under the same operation guard as a selected file. A late result cannot attach to a cancelled operation.

Prefer encoded media and bound it before copying. Some desktop screenshot sources supply only a bitmap. Permit the operating system's native bitmap representation up to the decoded pixel cap because a 4K capture already exceeds the encoded file limit. Convert it through the existing checked decoder and scaling path. Keep clipboard-only encodings inaccessible via file extension or guessed MIME.

Use native image APIs and the Rust X11 and Wayland clients with explicit transfer bounds. General clipboard abstractions that allocate the full image first cannot enforce the required source budget. Keep Windows raw handle access in one platform interop module. No terminal escape sequence reads the clipboard.

## Risks / Trade-offs

- [Delayed clipboard owner] → Bound streamed transfers, apply a progress wait and keep desktop calls off the terminal event loop.
- [Personal clipboard interference] → Use private native fixtures and deterministic image input in a dedicated terminal child.
- [Unexpected media disclosure] → Preserve draft review, remove and cancel, and keep raw data out of diagnostics.

## Integration contract

The platform returns an owned bounded representation or a small error. Connectors enforce media and decoded image limits before returning a prepared image. No provider, service or storage API changes.

## Operational surface

Linux native fixture jobs supply a disposable display. Test failures should identify the setup problem. Users on a terminal without a reachable desktop can still select an image by path. Existing command-line attachment and plain paste stay independent of desktop availability.
