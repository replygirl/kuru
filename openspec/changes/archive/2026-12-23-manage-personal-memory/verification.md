# Verification

## 1. Personal storage and maintenance [critical]

- [x] 1.1 @integration (agent) The checked personal owner allows bounded inspection, exact row deletion and active export. Invalid targets and stale opens do not alter records. -> The real owner returned checked status, bounded revisions and a three-record export. Forget removed exactly one owner record and one named entry. A read-only rejection left the surviving row intact. Missing storage stayed absent and an output under the personal root was refused.
- [x] 1.2 @integration (agent) Real Dolt backup and restore preserve records, history and origin, reject cross-scope images and reissue live authority. A live owner blocks purge, confirmed purge retains the marker and a restored store can also be removed. -> The macOS real-Dolt test refused purge with an active attachment, refused foreign identity verification and restore, and refused a project remap. After retirement it removed one tree, verified the existing marker, restored the exact image and earlier revision with a new instance, then purged the restored store and retained its marker and backup. All 16 focused storage checks passed.

## 2. Command selection and disclosure [critical]

- [x] 2.1 @e2e (agent) Compiled commands reject incompatible selectors, project-only actions and unconfirmed removal before activation. -> The compiled macOS CLI refused unconfirmed purge, mixed worktree selection, remapping, project actions and an absent personal store before creating memory. An unapproved backup parent was rejected before any native stage appeared.
- [x] 2.2 @e2e (agent) A provider-free CLI fixture exercises inspection, scoped export, native recovery and explicit removal under unusable workspace settings, preserving structured output and other scopes. -> Eight CLI cases passed on macOS. With invalid workspace TOML and no API key, personal status, history, owner and store notes, export, exact forget, backup and verification succeeded. A purge retained the same marker. Restore after moving the whole private data directory returned the original records. Project export excluded the personal text, project records survived personal removal, and project purge printed separate removal instructions and kept the personal row.

## 3. Compatibility and documentation

- [x] 3.1 @regression (agent) Run project lifecycle controls, scoped lint, type, repository, managed, format and public docs checks. -> 34 focused native storage checks and eight compiled CLI fixtures passed on macOS. After moving backup admission to an awaited filesystem worker, 32 affected storage cases and four CLI cases passed again. Host and Windows target lint for memory and CLI, type, format, repository, managed Cospec and public docs checks passed. Linux and Windows execution and workspace coverage remain with CI.
