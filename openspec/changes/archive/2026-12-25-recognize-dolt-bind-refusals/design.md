# Design

## Context

Kuru reserves a loopback port, releases it and starts Dolt on it, so another socket can take the port in between. The pinned engine is Dolt 2.3.5 (`ad65af6cc937`) with go-mysql-server `a939809e084d`. Reading that source gives three places that report the port as taken:

| Where | Condition | Text |
|---|---|---|
| Dolt `sqlserver/server.go`, `handleProtocolAndAddress` | a dial to the port connects | `Port N already in use.` |
| go-mysql-server `server/server.go`, `newServerFromHandler` | a second dial connects and the bind still succeeds, because both sockets share the port | `Port 127.0.0.1:N already in use.` |
| go-mysql-server `server/listener.go`, `NewListener` | the bind is refused | `listen tcp 127.0.0.1:N: bind: ` and the system error |

The third applies whenever the holder does not accept connections or arrives after the first dial. If the second dial connects and the bind is refused, only the third is returned.

Nothing more structured is available. `SqlServerCmd.Exec` prints the error unchanged and returns 1 for every startup failure.

## Goals / Non-Goals

**Goals:** Recognize every report the pinned engine makes for a taken port, on each supported platform.

**Non-Goals:** Preventing the race, changing the attempt limit or the deadline, or retrying any other bind failure.

## Decisions

Compare the whole line, as the two existing forms do. The third form is the fixed Go prefix for the selected endpoint followed by the cause of an occupied address. Go supplies that cause on Unix. On Windows, Go asks the system for its US English text and otherwise takes the system language, so both are compared.

Matching only the prefix was rejected. It would also retry a bind refused for lack of permission, which another port does not cure.

Testing whether the port can be bound after Dolt exits was rejected as well. The holder may be gone by then, and an unrelated failure could look like a collision.

## Integration contract

The supervisor gives the owned Dolt host 127.0.0.1 and a chosen port. Only its complete, drained output after a premature exit can establish a collision. A socket that is bound without listening makes the bundled engine produce the third report on demand.

## Risks / Trade-offs

An engine update can reword a report. The bundled-engine tests cover the first and third forms and fail if that happens. A form that is not recognized still ends the open with the private log kept.
