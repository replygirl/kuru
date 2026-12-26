# Design

## Context

The gateway owns bounded delivery of attachment bytes. Speech recognition accepts 16 kHz signed mono samples. The same fixed input must work whether the selected recognizer runs locally or uses an approved subscription.

## Goals / Non-Goals

**Goals:** Handle common messaging audio without additional installations. Keep work, output and metadata bounded. Reject invalid media with a fixed diagnostic.

**Non-Goals:** No playback of attachments, music library, general media tool, device control, new account access or new conversation block.

## Decisions

- Use the exact Symphonia release and a pure Rust Opus adapter. Select only needed container and codec features. Use memory-backed input and no external commands.
- Require a recognized container and one audio stream. Check packet count, rate, channels and duration. Convert incrementally to bounded mono output without trusting duration estimates.
- Leave channel consent and speech dispatch to the caller. Decode on a blocking worker and discard attachment data when finished.

## Integration contract

The gateway supplies at most 8 MiB and an optional normalized MIME hint. The connector returns signed 16-bit mono samples or a fixed failure. The hint cannot grant unsupported formats. Tests supply the same byte interface without any network or user data. No external identifier enters the speech API.

## Operational surface

Symphonia 0.6.1 and symphonia-opus 0.1.3 compile for the application target with ordinary Cargo. Decoding runs inside the host process on each platform and requires no listener, connection, secret, service container or runtime installer.

The connector owns the codec dependencies. Cargo pins the native Rust implementations in the ordinary workspace, including license information with existing speech notices. No external decoder is selected. A decode failure leaves typed interaction available.

## Risks / Trade-offs

Malformed compressed media can cost disproportionate memory or work. Bound both input and decoded output and inspect stream details before initializing the codec. Support a narrow format set and refuse unsupported variants.
