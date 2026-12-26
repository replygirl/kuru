# Design

## Context

The project owner already controls protected creation, conversion, native backup admission and interrupted publication. The terminal separates pure local inspection from configured project startup. Its interactive input, account prompts and transcript have different lifetimes.

## Goals / Non-Goals

Reuse owner operations at their existing admission points. Keep the setting out of project or managed control. Preserve plaintext defaults and the exact format of native backup restores. Personal data and credential migration remain separate work.

## Decisions

- Declare a boolean under memory in the original configuration schema. Check source layers before merging because later overrides could conceal a repository request. Keep default construction independent of the keychain.
- Admit explicit sealing after workspace and state checks, before automatic import or opening a live writer. An ordinary writable session would hold the very project authority conversion needs to exclude.
- Use terminal-only acknowledgement and hidden recovery entry outside the conversation. A value-bearing CLI option could leak through process inspection and shell history. Standard input used as a stream cannot confirm recovery. A headless project creation can reuse an existing confirmed key without prompting.
- Inspect fixed checked metadata for doctor. An owner or SQL open could request credentials or mutate a stopped project. A protected marker remains independent of deeper health.
- Preserve the representation of a restored native image. Converting a plain image during restore would silently add destructive publication and a new consent flow. Explicit sealing after the restore remains available.

## Risks / Trade-offs

[Interrupted consent] → The owner revalidates the pending marker and native item and refuses the project until confirmation.
[Untrusted path] → Use the retained workspace exclusion and existing authority preflight before the selected project operation.
[Confusing retained copies] → Name readable backups, exports and SQLite input in the warning and reference docs. Document readable metadata and the lack of secure erasure.

## Integration contract

Exercise CLI selection, source precedence, noninteractive refusals, marker-only diagnostics and local PTY handling with isolated stores. The installed native executable and real OS secret fixtures form separate acceptance work.

## Operational surface

The native terminal runs on the same macOS, Linux and Windows targets as the existing Kuru binary. It uses a local TTY and the operating system credential service or one explicitly supplied recovery key. No additional network listeners, container runtime, remote credentials or connection limits apply. The private memory service and bundled engine remain unchanged.
