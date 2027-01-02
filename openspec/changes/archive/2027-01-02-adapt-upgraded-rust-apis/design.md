# Design

## Context

The existing consumers assume boolean Windows file flags, a tokenizer that returns a single encoding and infallible process sampling. The new crates make these conversions explicit.

## Goals / Non-Goals

**Goals**

Keep file admission, reviewed text, completion answers and terminal fixtures equivalent as each consumer moves to the current library.

**Non-Goals**

Changes to model policy, protocol validation, delivery permissions, user commands and database formats are outside this migration.

## Decisions

- Convert byte flags locally using the Windows nonzero convention. Checking equality to one could admit a different nonzero deletion flag.
- Box the session and retained startup owner independently so the result stays small on both host and Windows builds. The worker still takes ownership of a ready session, and a failed setup retains the guard until cleanup.
- Use the inexpensive membership fallback directly. Pin test cancellation futures in place through the last poll.
- Load the pinned legacy JSON through the tokenizer converter and require one encoding with the old special-token options. Default options would add or hide special tokens.
- Verify that the clap conversion creates static completion metadata throughout the command tree. Dynamic script and delegate fields could start unowned processes.
- Validate terminal sizes before creating a child or changing PTY dimensions. Substituting a default size would hide invalid fixtures.
- Propagate errors opening the process census. An empty observation could look like successful cleanup. Keep optional host load readings optional.
- Box RPC startup payloads for the handoff and move a successful session back to its worker. A failed setup can carry a large Windows process owner until cleanup succeeds. The new crate layout exceeds the enum size threshold on more hosts. This keeps the existing owner and cleanup paths without expanding the platform-specific lint exception.

## Risks / Trade-offs

- [Risk] An upstream API may change token boundaries → compare both versions on the pinned vocabulary, with special tokens and multibyte text.
- [Risk] A target-specific conversion may compile only on macOS → check both Windows targets and retain native CI.

## Seam ownership

The platform package owns raw SDK records and native handles. Connectors own tokenizer data and inference sessions. The TUI owns clap conversion and its terminal fixtures. Delivery owns sampler threads and the observation result. No state crosses a new boundary.

## Operational surface

The native CLI and shell completions continue to run on the user's host.
The tests use local PTYs, loopback TLS peers and temporary files. They need
no live provider credentials. The Windows x64 and Arm64 runners retain their
native filesystem and terminal checks. Network listeners, session limits
and the installation layout are unchanged.

## Integration contract

Update the platform and model adapters first, then align test harnesses with the new constructors and rerun the existing tests. Any Windows nonzero flag is true. Keep the review prompt untruncated, preserve visible special tokens and reject ambiguous outputs. Completion data stays local and static. Test TLS uses the existing AWS-LC provider with safe protocol defaults.
