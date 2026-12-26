# Embed Kuru in Rust

A Rust application can own a conversation, stream its public events and ask a
person about tool calls. The pool runs in the host process. Kuru still chooses
speakers, keeps each part’s history private and enforces the same turn limits
and tool rules as a local session.

## Run the example

From a Kuru source checkout with the build tools installed, use a test project
and a separate private data directory. Configure a [provider](/reference/configuration)
first. For the default ChatGPT provider, sign in with
`kuru --profile default --data-dir ../host-data login` before starting the host.
The sample pins `default` so that a remembered terminal choice cannot move
the session to another account or store.
**A normal prompt can use your provider account and run permitted tools.**

```sh
mise run //packages/kuru-memory:bundle:prepare
mise run //packages/kuru-connectors:speech:prepare
mise exec -- cargo run --locked -p kuru --features sdk-example --bin kuru-sdk-host -- ./project ../host-data "Summarize this project"
```

If a host reports an unconfirmed ChatGPT account, including after an earlier
launch created the store before sign-in, open
`kuru --profile default -C ./project --data-dir ../host-data`.
[Review the destination](/guide/authentication#review-a-destination),
then retry the host. Watch stderr for launch warnings about unverified Git
worktree links and unavailable external agents. An unverified worktree uses
independent memory.

The [sample host](https://github.com/replygirl/kuru/blob/main/apps/kuru-tui/samples/host.rs)
prints the applicable workspace claims. Read them before typing `trust`.
Any other response declines. The session ID it prints is the optional fourth
argument on a later run. When presented with a tool request, type `once` to
allow that call, `cancel` to interrupt the turn or anything else to deny.
A separate instruction request shows a manifest. Type `trust-instructions` to
trust it once, `cancel` to interrupt or anything else to reject.
Keep decision input under the control of the person using the host.

## Build your own host

Depend on the `kuru` crate at `apps/kuru-tui` in a pinned source checkout.
The sample feature only builds the example executable. Prepare the verified
database and speech inputs before building and keep the checkout’s dependency
pins. The host launches its own verified copy of the database engine.

1. Call `kuru::sdk::dispatch_child()?` from synchronous `main` before starting
   threads, parsing arguments or reading input. **Return the exit code
   immediately if the call returns `Some(code)`.** This handles Kuru's private
   memory processes and the restricted Linux shell launch in this executable.
   On `None`, start a multithreaded Tokio runtime with I/O and timers enabled.
   The sample uses 8 MiB worker stacks. Existing hosts that keep only
   `dispatch_memory().await?` continue to handle memory processes. A restricted
   Linux shell request in such a host is refused before launching another copy.
2. Use `Builder::new(project, data)`. Keep the data base directory outside the
   tool root. Without a pin, preparation uses the terminal's remembered
   [local user](/concepts/data-privacy#local-user-profiles), falling back to
   `default`. Call `.profile("default")` to use the supplied directory itself
   or `.profile("robin")` to use `data/kuru.ids/u-robin` with Robin's settings
   and sign-in. Preparation checks the same name rules as the CLI. Match the
   user and base when signing in, granting trust and resuming a session.
   An optional `config(path)` is host authority. Never let the
   project select it. Use `resume(id)` for an existing session in its own
   checkout. Enable `review_tools()` for tool permission requests and
   `review_instructions()` for nested workspace instructions and selected
   project skill content. Each requires a human reviewer. Both default to off.
3. Await `prepare()`. Show all of `Prepared::review()` when present. Drop the
   prepared launch to decline. Use `open()` to enforce existing approvals or
   `approve_once()` only after a person agrees to those exact claims. Approval
   covers these startup claims only. Tool calls and supplemental workspace
   manifests have their own approval rules.
4. Save `Session::id()` and call `submit(prompt)`. Hold the returned turn ID.
   Read `next_event()` until settlement. A session accepts one active turn.
   To interrupt it, call `cancel(turn)` and keep reading for the outcome.
5. **Await `shutdown()` even on an error** before stopping the runtime.
   It requests cancellation of outstanding work and waits for cleanup.
   Interrupted work can already have had external effects. Check those
   outcomes before retrying.

## Handle events

- `Event::Update` contains the public session envelope with `seq`, `turn`,
  `kind` and `detail`. Track the sequence. On `terminal`, inspect
  `detail.status` and the available answer. A tool limit can be reached
  even when an answer is returned.
- `Event::Resync` reports missed updates and a current snapshot. Replace
  your view and sequence with the snapshot. A null `turn` means no active turn.
- `Event::Permission` is a private question. Display its full scope, preview
  and whole-tool indicator as untrusted text. Call `answer(request, decision)`
  with `Answer::AllowOnce` or `Answer::Deny`. A false result means the offer
  is no longer answerable. A deny rule always wins.
- `Event::Instructions` is a separate private question. Display the entire
  `manifest` as untrusted text. Call `answer_instructions(request, decision)`
  with `Answer::AllowOnce` or `Answer::Deny`. Neither decision persists. A
  newly instructed mutation returns for replanning before changing the file.

Remove either offer on `PermissionClosed`. Kuru refuses requests that need a
reviewer when the corresponding option is off or the entire encoded offer
exceeds 64 KiB. No partial manifest is offered. The host cannot answer one
kind of question with the other kind of reply.

The documented `kuru::sdk` surface and public event contract follow semantic
versioning. Breaking changes are named in the release notes. Accept additional
event variants and fields. Undocumented internals carry no compatibility promise.
