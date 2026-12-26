# Tasks

## 1. Produce native packages

- [x] 1.1 Generate the carrier inventory and stable manifest from the target catalog and checked candidate. Test exact contents, deterministic output and tamper refusal, then document local assembly.
- [x] 1.2 Add the package-owned launcher with no install scripts or runtime downloads. Check alias selection, streams, exit and refusal behavior against an isolated registry, and document Node and platform prerequisites.

## 2. Preserve install ownership

- [x] 2.1 Bind self-update refusal and update hints to the resolved npm layout on Unix and Windows. Test managed, missing and unrelated identities and pre-effect refusal. Document manager upgrade commands.

## 3. Integration

- [x] 3.1 Exercise delivery, app and repository checks and record native platform acceptance that still needs the release workflow.
