## ADDED Requirements

### Requirement: Native terminal client
The interactive terminal SHALL be the original client of the session host. The typed and wire clients MUST use the same driver for admission, turn execution, additions, ordering, cancellation, reviews and session changes. Local commands and their private presentation MUST stay local. The terminal SHALL support explicit grants to individual connections, and SHALL restore its console state when detaching.

#### Scenario: A second surface drives a terminal session
- **WHEN** an editor attaches to a terminal session and the person grants it drive access
- **THEN** an admitted prompt from either surface has one turn identity and one answer, the other surface sees its activity and a relay's command-like text is treated as a prompt.

#### Scenario: Retry a stored submission
- **WHEN** the person retries the last local submission from the terminal while a client is attached
- **THEN** both surfaces see that submission's original turn identity, activity and settlement, including when the stored result is reused

#### Scenario: Terminal decisions
- **WHEN** a tool or instruction review occurs in an attached session
- **THEN** the terminal can make all permitted decisions on the complete scope, an ordinary drive grant cannot decide them and stale replies do not reach another request.

#### Scenario: A scope the terminal cannot show in full
- **WHEN** the exact scope of a tool request is too long or too sensitive to display completely
- **THEN** only the terminal is asked, it sees why the scope cannot be remembered, and it can allow that one use or deny it

#### Scenario: Leave the terminal
- **WHEN** the terminal detaches after a prompt is admitted
- **THEN** the host keeps the driver's claim through settlement and remaining connections, closing when no client or accepted work remains.

#### Scenario: Replace a session
- **WHEN** the terminal switches sessions
- **THEN** the local selection and workspace checks still apply, a connected observer cannot follow into a different session and the fresh service projects only the selected conversation.
