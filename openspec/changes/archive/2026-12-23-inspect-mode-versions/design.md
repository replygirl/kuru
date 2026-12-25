# Design

## Context

The memory service returns a checked revision and optional opaque membership. A live membership change or a different session generation can make today's wording inconsistent with that revision.

## Goals / Non-Goals

Give both history surfaces the same small typed projection. Keep raw membership out of the presentation layer. No new actor tool, status display, history rewrite or model invocation.

## Decisions

1. Read only the requested reachable revision. Project the existing writer data and deduplicate instruction evidence by writer and digest. Decode historical membership internally and reveal only the exact matching part instruction. A missing or different digest leaves explicit unavailable wording.
2. Use `kuru memory history --revision HASH` and `/memory-history HASH`. Preserve the default list and reject ambiguous combinations and invalid input. Let `--check-wording` call the independent comparison against the selected mode on a read-only open.
3. Render a caption for the highlighted mode in the existing picker. Keep labels and digests apart from the actual submitted name. Avoid repeatedly hashing definitions during redraw.

## Risks / Trade-offs

- [Unrelated private material leaks during inspection] → Test exact historical matching with private sentinels, generated identities and wrong digests.
- [Large revision detail hides the relevant fields] → Use the existing scrollable report and preserve complete command output.
- [Inspection changes history] → Compare the head across real CLI and TUI inspection and include rejection cases.

## Operational surface

No new mode configuration, imports or services. Revision details are an explicit operator request. The command-line comparison uses the selected existing store without starting an agent.
