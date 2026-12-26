# Verification

## 1. Recovery across calls [critical]

- [x] 1.1 @regression (agent) Exercise sibling tools over stdio and HTTP after a matched error -> On macOS the new test first lost the sibling route. The fixed stdio subprocess and HTTP peer each received one update and one status call, in order on a single session. The private message stayed out of the diagnostic and the effect remained uncertain.
- [x] 1.2 @regression (agent) Refuse HTTP retirement with 403 and rediscover -> The loopback HTTP fixture initially returned a stale tool after 403. It now sees one failed DELETE, then a fresh initialize without a session ID and the new listing. The retired route stays unavailable.
- [x] 1.3 @integration (agent) Check malformed replies, transient retirement failures, link offers and expired sessions -> All 35 selected connector tests passed on macOS, including mismatched IDs, retried server-error cleanup, link requests, expired sessions and content reads. Host all-target Clippy passed. PR CI exposed a stale ToolHost assertion on the matched stdio error. The updated macOS run passed the nine retention and ToolHost cases. A sixth request now proves the same connection accepts another call after a private error without a replay. The malformed HTTP response still reports an unavailable peer. Cross-platform verification of this correction is left to CI.
