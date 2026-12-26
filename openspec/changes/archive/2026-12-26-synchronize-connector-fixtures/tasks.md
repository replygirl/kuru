# Tasks

## 1. Check completion

- [x] 1.1 Verify provider startup timeout, refusal of replay after disconnect and local logout on redirect and incomplete replies with independent peers. The timeout, ambiguous disconnect and incomplete revocation cases passed with real local sockets on macOS.
- [x] 1.2 Verify that acquiring the MCP lease after revocation observes the settled deletion and preserves sibling route checks. Check formatting and connector lint. Both account and route cases passed against isolated native fixtures. Formatting and all-target connector Clippy passed. Hosted CI and native Windows remain pending.
