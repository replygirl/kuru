## ADDED Requirements

### Requirement: Permission before hosted web search

Kuru SHALL offer `web_search` as a native function only on a search-capable ChatGPT subscription. The effective query MUST pass normal hooks, tool budgets and permission rules before leaving Kuru. The default SHALL be ask. A separate authorized request MUST require hosted web search and include only the query and fixed search instructions. No ordinary part request SHALL carry a hosted search tool.

#### Scenario: Search proposed or rewritten

- **WHEN** a part proposes a query or a pre-tool hook changes it
- **THEN** the effective query is subject to the search permission and explicit deny wins
- **AND** a missing approval produces a structured refusal without dispatch, including headless calls

#### Scenario: Route or credentials change

- **WHEN** an API-key or demo route is active, or the subscription destination differs from the one that received the tool
- **THEN** no hosted search is sent through the unavailable or substituted route
- **AND** `web_fetch` remains subject to its existing transport and address policies

#### Scenario: Results and evidence

- **WHEN** a separate subscription reply proves a completed search with usable source addresses
- **THEN** the actor receives bounded, redacted, explicitly untrusted evidence and its sources with omissions visible
- **AND** the search request and reply do not replace pending private actor continuation data

#### Scenario: Refusal or malformed evidence

- **WHEN** the request fails, the service refuses, or the reply lacks trustworthy search evidence
- **THEN** the tool returns a bounded Kuru-authored error without remote diagnostic text, credentials or an invented source

## MODIFIED Requirements

### Requirement: Explicit bounded tools

Filesystem tools MUST enforce canonical workspace containment and protect instruction/configuration paths. Mutations and shell execution MUST require explicit opt-ins and matching workspace approval when automatic ancestor configuration contributes their effective grant. Shell execution MUST have independent stdout and stderr retention bounds and checked native settlement. Foreground commands MUST have bounded inactivity or an explicit timeout.

#### Scenario: Built-in shell authority
- **WHEN** the shell is enabled
- **THEN** it SHALL be described as process authority rather than a filesystem sandbox
- **AND** workspace approval does not widen tool roots or make private same-user state inaccessible to a shell

#### Scenario: Finite shell environment
- **WHEN** the built-in shell starts
- **THEN** The built-in shell MUST receive only this finite inherited compatibility environment when each entry exists. Unix entries are `PATH`, `HOME`, `USER`, `LOGNAME`, `TMPDIR`, `TMP`, `TEMP`, `LANG`, `LC_ALL`, `LC_COLLATE`, `LC_CTYPE`, `LC_MESSAGES`, `LC_MONETARY`, `LC_NUMERIC`, `LC_TIME`, `TZ`, `NO_COLOR`, `XDG_CONFIG_HOME`, `XDG_CACHE_HOME`, `XDG_DATA_HOME`, `XDG_STATE_HOME` and `XDG_RUNTIME_DIR`. Windows entries are that same set plus `USERNAME`, `USERPROFILE`, `HOMEDRIVE`, `HOMEPATH`, `APPDATA`, `LOCALAPPDATA`, `ProgramData`, `ProgramFiles`, `ProgramFiles(x86)`, `ProgramW6432`, `PROCESSOR_ARCHITECTURE`, `PROCESSOR_ARCHITEW6432` and `PATHEXT`, using ordinal case-insensitive names. Windows MUST derive `SystemRoot`, `WINDIR` and `ComSpec` from the native system directory instead of inheriting their values, and MUST use the conventional `.COM;.EXE;.BAT;.CMD` `PATHEXT` only when the parent has none. Case-equivalent duplicates of inherited compatibility names MUST fail deterministically rather than select an ambiguous value. Duplicates of excluded names and native-derived OS path names MUST NOT affect the projection.
- **AND** Every other inherited entry, including provider/authentication values, proxy configuration, SSH-agent handles, arbitrary `KURU_*` entries and shell startup inputs, MUST be absent. `PSModulePath` MUST remain absent so the selected stock Windows PowerShell reconstructs its standard modules. This variable reduction MUST NOT be described as containing the shell's filesystem, process or network authority, and an allowlisted name MUST NOT be treated as proof that its value is nonsecret. Configured stdio MCP inheritance and `McpConfig.env` overrides MUST remain unchanged.

#### Scenario: Reserved Unix worker admission
- **WHEN** Kuru receives a Unix shell invocation
- **THEN** The built-in Unix shell MUST reserve one fixed process-wide retained-owner admission slot before it creates an OS worker or process; no registry, dropped registry, caller, or parent runtime may bypass that shared bound. Capacity exhaustion MUST fail immediately with fixed Kuru-authored text, without a queued waiter, worker, or process. That slot MUST follow the independent owner through its root child, stdout/stderr readers, exact workspace `Directory`, and every unconfirmed cleanup retry; it MUST release exactly once only after a worker terminates before spawning a child or confirmed root reap and group absence.

#### Scenario: Shell progress and time limits
- **WHEN** a foreground shell invocation is accepted
- **THEN** the default MUST detect 30 seconds without progress from acceptance, renewable only on bounded per-stream output and lifecycle milestones
- **AND** an explicit caller timeout MUST remain fixed from acceptance even as output arrives
- **AND** excess output, polling or UI redraws MUST NOT extend either bound

#### Scenario: Settled shell outcomes
- **WHEN** a Unix shell worker reaches a terminal condition
- **THEN** Natural completion MUST require both pipe EOFs and non-reaping root-exit observation, terminate remaining members of the original group before reaping the root, preserve that root's original status, and observe group absence before returning success. Timeout, overflow, read failure, caller loss, parent-runtime loss, and shutdown MUST enter the same owned cleanup path without replacing the primary failure.

#### Scenario: Worker publication order
- **WHEN** a Unix worker resolves its own cleanup attempt
- **THEN** After confirmed cleanup, or after a worker terminates before spawning a child, the worker MUST remove only its own registry reservation before publishing its result to the caller. A spawned worker whose cleanup remains unconfirmed MUST remain registered and retain its admission slot until later confirmation. Its indefinite retained cleanup MUST make one phase-safe existing cleanup observation, then use capped exponential retry intervals before its next actual platform observation; it MUST never abandon confirmed ownership, introduce a give-up deadline, or signal a numeric PID after the owned group’s phase no longer permits it.

#### Scenario: Shell registry shutdown
- **WHEN** the tool host closes
- **THEN** `ToolHost` shutdown MUST close shell registration, request cancellation, and await all registered owners while each makes checked progress while still running MCP cleanup. A bounded unconfirmed result MUST leave the independent worker holding its process, pipe, workspace capability, and admission slot until later reap and absence confirmation; it MUST NOT claim synchronous cleanup. This ownership is limited to the built-in shell and MUST NOT claim control of escaped processes, the memory writer lease, or configured MCP lifecycles.
- **AND** elapsed time alone MUST NOT establish exit or confer signal authority

#### Scenario: Bounded tool projections
- **WHEN** Kuru publishes tool output
- **THEN** Built-in file-read and shell output that exceeds its retained-output budget MUST remain a bounded visible head-and-tail excerpt after recognized-secret projection, rather than fail solely for crossing that retention budget. The excerpt MUST keep UTF-8 boundaries and every visible recognized-secret marker whole. Model-facing tool receipts MUST retain the call ID and valid JSON while applying the same bounded excerpt rule. MCP stdio, HTTP JSON, and SSE framing/parser admission bounds remain separate protocol limits.

#### Scenario: Unix shell admission is process-wide
- **WHEN** independent shell registries retain owners until their shared fixed admission cap is occupied
- **THEN** a later shell request receives the fixed capacity error before a worker or child starts, and no registry can exceed the shared cap.

#### Scenario: Unconfirmed shell ownership retains its slot
- **WHEN** a caller and its registry are dropped after an owned cleanup remains unconfirmed
- **THEN** the retained worker keeps its admission slot and later releases it exactly once only after phase-safe reap and group-absence confirmation.

#### Scenario: Retained shell observations are paced
- **WHEN** cleanup remains unconfirmed after the observer reports stalled cleanup
- **THEN** the worker retains the owned group indefinitely but makes actual phase-safe cleanup observations at capped exponential intervals rather than repeatedly running a short polling window.

#### Scenario: Symlink escape
- **WHEN** a filesystem call follows a workspace symlink outside the root
- **THEN** the operation fails without modifying the outside file.

#### Scenario: Pending shell or write grant
- **WHEN** an automatic ancestor enables shell or writes without matching approval
- **THEN** the tool host neither exposes nor executes that authority.

#### Scenario: Authorized shell receives finite compatibility environment
- **WHEN** an authorized built-in shell starts from a parent containing the documented compatibility entries plus fake provider, proxy, SSH-agent, Kuru, loader and startup-injection values
- **THEN** the real child observes the exact applicable compatibility values and none of the other parent entries, while its ordinary cwd, command discovery, output, timeout and cleanup behavior remains available.

#### Scenario: Stock Windows shell uses native baseline
- **WHEN** the built-in shell starts native Windows PowerShell with case-varied environment names, an inherited `PATHEXT` or no `PATHEXT`, and hostile replacements for OS shell paths and `PSModulePath`
- **THEN** it uses the native-derived system paths, preserves the sole inherited `PATHEXT` or the conventional fallback, rejects case-equivalent ambiguity, reconstructs stock modules and receives no `PSModulePath`.

#### Scenario: Configured stdio MCP retains its environment contract
- **WHEN** a configured stdio MCP starts after built-in shell minimization with one fake inherited non-allowlisted sentinel and one explicit `McpConfig.env` override
- **THEN** the MCP child receives both under its existing contract rather than the built-in shell projection.

#### Scenario: Unix root exits with a silent descendant
- **WHEN** both shell pipes close and the root exits while a same-group descendant remains alive
- **THEN** Kuru terminates the remaining group before root reap and returns the exact root status only after group absence is observed.

#### Scenario: Unix shell caller disappears
- **WHEN** a shell call or its parent Tokio runtime disappears after launch
- **THEN** the independent registered owner retains the child, pipes, and workspace capability through bounded cleanup, and `ToolHost` shutdown observes confirmation or reports that ownership remains unconfirmed.

#### Scenario: Unix worker is delayed before launch
- **WHEN** a registered worker is delayed beyond its command and cleanup silence bounds while no child has spawned
- **THEN** the caller returns a fixed bounded cancellation or unconfirmed-cleanup result, and the later worker observes cancellation and starts no child.

#### Scenario: Confirmed worker publication has no stale reservation
- **WHEN** a confirmed Unix shell worker wakes its result receiver while another shell owner remains registered
- **THEN** its own reservation is already absent and the other owner remains registered.

#### Scenario: Unix ownership observation remains interrupted
- **WHEN** repeated bounded `EINTR` leaves an owned root anchored without cleanup progress
- **THEN** the caller receives a fixed unconfirmed result while the registered worker retains ownership, later makes its one destructive transition after a valid observation, and never signals again after that transition starts.

#### Scenario: Oversized built-in shell streams
- **WHEN** shell stdout or stderr exceeds its independent retained-output budget
- **THEN** the completed tool result preserves a marked head and tail for that stream, drains both streams through EOF within the existing operation and cleanup authority, and does not combine their budgets or extend its deadline.

#### Scenario: Tail survives a model receipt boundary
- **WHEN** a projected built-in tool result exceeds the model receipt budget
- **THEN** the receipt remains valid JSON with its original call ID and contains a marked head-and-tail excerpt without a partial recognized-secret marker.
