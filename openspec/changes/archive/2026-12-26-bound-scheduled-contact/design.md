# Design

## Context

The existing access book places a sender and a disclosed room behind a local binding ID. Opening a session or redirecting the binding rotates that ID. Ordinary delivery deduplication uses a short window. A scheduled attempt, including an interrupted one, must stay inspectable without a time limit.

## Goals / Non-Goals

The policy makes all due and charge decisions under a caller-supplied clock. It has no clock thread, model, scheduler, credentials, path access or outbound client. Direct calendar and timer integration will consume the same state transitions.

## Decisions

Keep the policy in kuru-gateway. Its Book owns the installation, conversation, sender, binding and reviewed project. A redirect changes the binding ID. Re-resolve that ID and compare the sender, conversation, session and project before dispatch. A plan carries no permission to read a session or contact an account by itself. Project-local storage would miss a charge in another project.

Use one schedule per installation and conversation, including the thread, even when two senders use a group. Off removes the plan, never a charge. Count by the destination and UTC day. A monotonic high water mark refuses a backwards clock until it catches up. Advance from the scheduled slot instead of from the time a late job ran. Never loop through missed slots. Counting only acknowledged messages would let an uncertain delivery bypass the cap. Use one per conversation and three in total per UTC day by default, with explicit positive local overrides.

The selected local user owns the state. Use a short operation lock to read the current plan and persist each transition. Retain a separate dispatch lease while a turn runs and while delivery is uncertain. Other processes can switch a plan off while an answer is being prepared. Recheck revocation and both caps before persisting a send intent. A charge remains counted after an uncertain send. A single lock held across generation would prevent a user from promptly turning contact off.

Keep one active receipt and a monotonically numbered history. Retain immutable receipts outside the small state used by a wake-up. Recover an interruption before delivery as blocked and after recording an intent as uncertain, unless a checked terminal record already proves its result. Never include the pairing code, bot token, purpose or generated text in an attempt record. Replaying the entire history at each wake would grow linearly with the account's age.

## Risks / Trade-offs

- [Clock jump] → A fast clock can skip intervals. Keep the most recent eligible slot and never infer extra credit on a rollback.
- [Ambiguous send] → Publish a charged intent before the effect. Leave it counted even when the remote receipt is lost.
- [Stale binding] → Require the same active destination and current session at both authorization checks.
- [Malformed state] → Refuse unsupported or inconsistent records. Apply bounded private state reads in the owning application.

## Integration contract

A single caller holds the dispatch lease from reservation through receipt publication. It persists a successful transition before invoking any next action and must discard a failed mutation. Recovery uses the prior durable record. Independent callers share the short state lock for changes to caps or enabled plans. A fixture exercises that contract without running an OS job.
