# Spec Delta

## ADDED Requirements

### Requirement: Checked linked worktree resolution

Project resolution SHALL keep the exact opened workspace separate from its
memory path. A link MUST prove both Git records and the common repository
through checked native paths before selecting another directory's memory
identity. Resolution MUST work without an installed Git. A stored workspace
origin MUST require fresh proof before use and SHALL convey no tool authority.

#### Scenario: Linked checkout
- **WHEN** the nearest Git file points to a repository worktree record whose common directory and return path agree
- **THEN** the memory path is the corresponding directory of the main checkout or bare repository, even if its suffix exists only in the linked checkout.

#### Scenario: Independent or unconfirmed checkout
- **WHEN** the directory belongs to a separate clone or submodule or a link is missing its proof
- **THEN** the opened directory retains its own identity and any unverified link yields an explicit reason before a caller can select storage.

#### Scenario: Relocation or replacement
- **WHEN** a saved workspace is located from the same project after a checkout move
- **THEN** only the original physical worktree record, checkout and opened directory with a newly confirmed link identify the workspace, and missing or substituted directories grant no fallback.

#### Scenario: Unsafe path
- **WHEN** a repository link traverses an untrusted symlink, reparse point, ambiguous component or path escape
- **THEN** the claimed memory path is unavailable, including through a substituted projected subdirectory.
