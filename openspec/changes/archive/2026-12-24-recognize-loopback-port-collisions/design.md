# Design

## Context

The private server log in Ubuntu job 159334129270 contains `Port 127.0.0.1:45821 already in use.`. Our matcher required `Port 45821 already in use.` and therefore skipped the supervisor's existing recovery path.

## Decisions

Compare entire lines with the two spellings generated from the selected port. Keep cleanup, log draining, cancellation and the existing attempt and elapsed-time limits in the supervisor.

## Integration contract

The supervisor configures the owned Dolt server with host 127.0.0.1 and a selected u16 port. Only its complete, drained output from a premature exit can establish a collision. A controlled child can replay the host-qualified report on any selected port. Bundled engine tests check the real listener and endpoint lifecycle independently.

## Risks / Trade-offs

Other messages remain terminal. The existing unrelated port holder must remain untouched, including after the last permitted attempt.
