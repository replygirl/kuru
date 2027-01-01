# Proposal

## Why

The Codex project policy blocks general workflow dispatch. The maintainer wants Codex, Claude Code and OpenCode permission for the two budgeted evaluation workflows on Kuru’s main branch while retaining existing restrictions elsewhere.

## What Changes

- Add two explicit grants to the hand-authored Codex project policy. Bind each to GitHub.com, `replygirl/kuru`, `main`, the workflow filename and the permitted inputs. Keep Codex’s general block in force.
- Match those grants in the existing Claude Code settings and a minimal OpenCode project file. Preserve every unrelated rule.
- Document the scope and check both grants and near misses with the Codex policy checker. This change does not itself run either workflow.

## Impact

The hand-authored Codex and Claude Code project rules, a root `opencode.jsonc` and the contributor guide. No account overrides, service keys, workflow contents, budgets or runtime behavior change.
