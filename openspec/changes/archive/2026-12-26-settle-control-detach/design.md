# Design

## Context

A user may close the command's stdin immediately after seeing the host's detach result. The reply and either end of file travel on separate streams. Waiting for a second EOF after a terminal reply can send a needless request to a host that has already detached the caller.

## Goals / Non-Goals

Finish immediately after the terminal acknowledgement and keep the complete output visible. Leave owner cleanup, pending turns, implicit input close and ordinary errors unchanged.

## Decisions

Use the host's explicit successful detach result as a completion signal after forwarding it. Drive the production relay with framed inputs and acknowledged writes so a test can hold the upstream socket open past client EOF.

## Risks / Trade-offs

A closed output before the acknowledgement is written remains an error. Notifications and ordinary results must not finish an active stream.

## Integration contract

The local host sends one terminal response to a valid session.detach call. The user sees its ID and any withdrawn input. A relay-generated detach during implicit close stays private.
