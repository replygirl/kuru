# Verification

## 1. Access [critical]

- [x] 1.1 @integration (agent) check schemas, validation and selectors under both client forms, including saved grants and name changes -> Core parser and schema agreement and the connector server suite passed both wire versions, invalid labels, relationships and delivery shapes. A changed label cannot reuse another receipt.
- [x] 1.2 @e2e (agent) run both real client forms with missing, ask, deny and allow rules -> Eight real MCP process tests passed, including independent delivery permission and no storage activation on refused calls.

## 2. Delivery [critical]

- [x] 2.1 @runtime (agent) compare part, relationship, archived, absent and ambiguous recipients with actual history and note reads -> The runtime test read history and notes after direct and relationship delivery. Inactive, missing and ambiguous recipients refused and only the active named recipient received the envelope.
- [x] 2.2 @eval (agent) inspect the actor input, retained history and memory export with an adversarial name and private sentinels -> Runtime projection and the real client export fixture retained untrusted source and wording in the private message. The receipt omitted the message and private actor context.
- [x] 2.3 @runtime (agent) retry exact and mismatched deliveries across reconnects, test refusal and uncertain writes -> The managed service committed and lost a reply under the fixture barrier. Subsequent writes were fenced. After reconciliation the retry returned the original result without a new revision. Changed content and attribution refused.
- [x] 2.4 @e2e (agent) exercise both protocol families against the real binary and continue a delivery conversation -> The real client reconnected after losing the reply, found exactly one exported delivery and continued that session through ask_pool. Both protocol families passed.

## 3. Compatibility

- [x] 3.1 @equivalence (agent) check CLI help, manual, configuration, docs, formatting and platform lints -> Inspected the built mcp serve help and generated manual. Scoped host and Windows-target lint, formatting, configuration schema, documentation build, content and repository checks passed. Native Windows execution remains with CI.
