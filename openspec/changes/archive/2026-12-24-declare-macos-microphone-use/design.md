# Design

## Context

The installation consists of one native command. Apple associates the microphone purpose with its property list and the audio input entitlement with its hardened runtime signature.

## Goals / Non-Goals

**Goals:** Make the shipped identity eligible to request access during deliberate dictation. Preserve the signing boundary and single-file installation.

**Non-Goals:** No new release action, alternate signing identity, persistent recording permission or automatic test of a user's microphone.

## Decisions

- Link a small information property list directly into the macOS application. A separate bundle on disk would not follow the existing update contract.
- Add only the audio input entitlement to the production signing arguments. Keep validation of the developer identity, timestamp and runtime flags intact. Exercise the same entitlement file in an isolated, locally signed native fixture.

## Operational surface

The Darwin build uses its target linker to create the executable metadata. The macOS signing task uses the existing signing keychain and notarization inputs, without a new service, connection or secret. Native tests use temporary private copies and an ad hoc signature. The OS still controls individual microphone decisions.

## Integration contract

Apple's audio-input entitlement is a boolean in the entitlements property list. The purpose string is carried in the Mach-O information property list. A successful ad hoc signature does not establish Apple notarization or actual microphone permission.

## Risks / Trade-offs

Paths can contain punctuation and spaces. Forward the file path as one linker argument. Only link this metadata into the macOS application target. Inspect the linked executable and signing fixture without requesting input.
