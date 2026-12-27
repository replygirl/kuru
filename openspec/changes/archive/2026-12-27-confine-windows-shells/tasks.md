# Tasks

## 1. Native process isolation

- [x] 1.1 Add scoped Windows launch support under the existing explicit handle and Job owner. Prove actual process identity, module startup, listener isolation and descendant cleanup with native controls.
- [x] 1.2 Add private communication over preconnected handles and test bounded handshake failure before user source delivery.

## 2. Checked live files

- [x] 2.1 Capture workspace, private and configuration exclusions, scratch and extra roots. Check literal operations, aliases, invalid paths and byte limits with isolated file fixtures.
- [x] 2.2 Provide bounded PowerShell file commands over that channel. Exercise useful reads, writes, rejected names and read-only behavior in a real PowerShell session and describe supported syntax.

## 3. Selection and settlement

- [x] 3.1 Route foreground, composer and background launches through the retained worker. Verify a missing boundary never starts user code, timeout and stop keep ownership, and unrestricted remains unchanged.
- [x] 3.2 Surface Windows scope and failure timing in approval, descriptions and documentation. Check CLI and tool output, managed locks and documentation links.
- [x] 3.3 Record native integration on both Windows architectures, confirm the scoped lint and tests and check the Cospec record against those results.
