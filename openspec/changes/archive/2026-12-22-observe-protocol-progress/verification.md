# Verification

## 1. Outbound protocol progress and silence [critical]

- [x] 1.1 @integration (agent) run real HTTP response and web fetch fixtures across an advanced clock -> 18 matching HTTP and web tests passed on macOS. The TCP client accepted two reads three quarters of an interval apart, then timed out on silence. Separate paced resolutions across a redirect succeeded and a pending resolver expired before dispatch.
- [x] 1.2 @integration (agent) exercise MCP response, cancellation and resumption -> Nine macOS MCP recovery tests passed, including a POST and GET each delayed by three quarters of one idle interval, broken bodies, aborted requests, bounded resume cycles and no repost.
- [x] 1.3 @integration (agent) exercise native stdio requests plus controlled fragmented pipe reads and writes -> All 18 filtered macOS RPC and recovery cases passed. A controlled clock and duplex pipe showed partial reads and writes surviving gaps and silence expiring. A compiled peer exhausted the side-message allowance with a ping and notifications. Cancellation and transferred hold tests passed.
- [x] 1.4 @eval (agent) submit a tool call and a queued stale route across an expired MCP session -> The expired-call and queued-route regression passed. It observed a single tools/call and rechecked the queued route against the newly filtered catalog.

## 2. Issuer and callback timing [critical]

- [x] 2.1 @integration (agent) drive a loopback callback with advancing time and invalid or silent peers -> Three targeted callback tests passed on macOS. Delayed registration left the full browser wait intact, the loopback server refused wrong state and expired without resetting, valid state completed once, and controlled fragment reads outlived a single window while a silent partial request expired.
- [x] 2.2 @integration (agent) drive issuer-paced device polling and delayed presentation -> All 13 MCP OAuth tests passed on macOS. A controlled clock and real loopback issuer recorded 60-second pending and 65-second slow-down gaps under a 3,601-second grant. Cancellation and presenting that grant again after expiry issued no further requests.
- [x] 2.3 @regression (agent) run isolated OAuth binding, native credential and cancellation fixtures -> Before the final state-expiry case, all 358 connector tests passed on macOS. These included OAuth binding, rotated native credentials, trust and permission refusal, transferred cancellation, and a held alias returning busy after a controlled interval. The owner retained the lock until released and another alias remained available.
- [x] 2.4 @e2e (agent) run direct CLI MCP output and refusal fixtures in isolated projects -> Both macOS CLI runs passed all six isolated cases, including after the state expiry refinement. Synthetic verified HTTPS device login and logout, one local browser callback, refusal of unselected aliases, stdio and HTTP trust gating, projected tool stdout and projected failure stderr all passed.
- [x] 2.5 @integration (agent) connect before state expiry and advance through expiry before the final fragment -> Four focused macOS callback cases passed after review. A real TCP peer connected with one second of state validity left. Supplying the rest of an otherwise valid callback two controlled seconds later failed with expired state even though the idle limit was five seconds.

## 3. Delivery

- [x] 3.1 @regression (agent) verify connector lints, formatting and published documentation checks -> The connector host and x86_64 Windows-target Clippy checks, mise format:check and docs:check passed. The repeated local docs build and checks validated the revised MCP, A2A and web fetch reference pages, generated-site links and content. Native Linux, Windows and workspace coverage remain CI checks. Live provider login and deployment were outside scope.
