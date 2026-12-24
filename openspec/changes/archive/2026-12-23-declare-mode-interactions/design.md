# Design

## Context

The existing edge rule binds member order to the active session while
the stored relationship ID uses the kind and sorted members. Its grants,
visibility, participation and tool budgets already constrain every action.

## Goals / Non-Goals

Reuse that boundary. Keep the fixed reference modes, their canonical
instruction bytes and stored history readable. Exclude new frameworks,
background agents, automatic arbitration, clinical meaning and inferred
opinions about the person.

## Decisions

- Keep the three stable identifiers and extend the data representation with
  checked local names. Resolve an offered name through the current edge table.
  Aliasing a new kind to a reference kind would collapse memory identity.
  Only a declared combination of the actual members can affect their voice.
- Keep the conflict's matter and scope with its rule and its progress in the
  checked project store. Tie opening to relationship admission. Use existing
  write conditions to avoid lost votes. A focus counter would forget open
  matters too early. Agreement needs all participants, confrontation needs
  both sides, a limit belongs to one member, and a third position belongs
  to the separate relationship voice. None confers standing authority.
- Make asking a deliberate tool action. Use one normal, tool-free consultation
  with only the requested step and permitted requester identity. An ordinary
  peer message could reveal the withheld content too early. Bind an acceptance
  to that pair, step and turn. A recipient can withdraw it and the next turn
  starts without it. No background request or unbounded sequence of retries
  is needed.
- Attach the source impression to the consuming actor's permitted copy.
  Preserve the canonical sender and contribution in the normal audit path.
  Rewriting the stored sender would mislead later turns and the person.

## Risks / Trade-offs

- [Hidden authority] → Recheck actor identity, voice, direction, scope,
  visibility, conditions and tools on the actual delivery. Keep the existing
  participation and action counters.
- [Uncertain writes] → Reuse checked state publication and reject stale
  input before mutation. Reopen real memory and retry a completed turn.
- [Exposure through notices] → Use bounded typed observations. Omit raw
  contributions, requests, votes in prose and private histories.
- [Ordinary cost] → Skip interaction reads and extra offers when absent.
  Keep existing reference request fixtures green.

## Operational surface

All new actions run under the selected private project owner and the live
turn. The local checks use isolated providers and stores. They add no service,
external publication, dependency, deployment step or live login.
