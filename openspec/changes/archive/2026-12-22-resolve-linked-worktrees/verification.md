# Verification

## 1. Repository identity and projection [critical]

- [x] 1.1 @integration (agent) create actual linked worktrees inside and outside a main checkout, a clone and a bare repository -> On macOS, real_git_links_move_and_delete converged on the exact native scope of each main or bare repository. The inside and outside worktrees kept distinct workspace paths. The ordinary clone and submodule retained independent identities.
- [x] 1.2 @integration (agent) exercise relative records, a submodule marker and a branch-only subdirectory without Git discovery -> The same fixture resolved the outside checkout again in a fresh child with only the isolated fixture directory on PATH. Relative forward, reverse and common records resolved a Unicode branch-only suffix without creating it in the main checkout.

## 2. Revalidation and refusal [critical]

- [x] 2.1 @integration (agent) change links or substitute record, project or workspace directories -> An invalid, one-sided, overlong, hard-linked or symlinked pointer produced an independent path and a notice. Replacing the physical record, checkout, workspace or projected directory defeated both retained and saved lookup. Checked malformed catalog fields and a native byte path round trip.
- [x] 2.2 @integration (agent) relocate and delete an actual linked checkout -> Git moved the linked tree, the prior retained resolution failed, and lookup from its sibling found the same workspace under its new name. Removal prevented lookup from both siblings and the main checkout.

## 3. Repository checks

- [x] 3.1 @regression (agent) run targeted tests, both lints, typecheck, formatting, docs and change validation -> All eight macOS linked_worktrees integration cases passed. Memory host and Windows-target lint, typecheck, formatting, docs build and links, repository, managed and strict change checks passed. Native Linux, Windows, the Linux invalid filename case and combined coverage remain CI work. Service and UI adoption are separate changes.
