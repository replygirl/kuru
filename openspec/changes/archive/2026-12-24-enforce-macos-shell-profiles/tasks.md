## 1. Enforce the native launch policy

- [x] 1.1 Build the parameterized macOS policy and test it through actual system launches. Cover protected names and aliases, private state, network boundaries and process-group retention.
- [x] 1.2 Carry checked roots and a fresh scratch directory through the existing worker. Require an acknowledgment before announcing a job. Preserve ownership, timeouts, startup refusal and cancellation.
- [x] 1.3 Exercise real profile behavior for descendants and background jobs, including the existing unrestricted path.

## 2. Report the effective boundary

- [x] 2.1 Distinguish a startup refusal from a possible denial after command effects. Require a fresh attended one-time answer and test that an ordinary failure never prompts or replays.
- [x] 2.2 Keep profile evidence in bounded results and receipts. Update the tool description and docs with protected path classes, limitations, network and command compatibility.

## 3. Prove the installed path

- [x] 3.1 Verify macOS profile calls after installation and after the packaged offline update, using only test-owned data.
- [x] 3.2 Run focused checks, host and Windows-target lint, tooling, formatting, docs and Cospec checks. Record the exact host and any unverified platform behavior.
