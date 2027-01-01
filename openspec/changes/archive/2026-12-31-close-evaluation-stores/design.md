# Design

## Context

A fixture timeout can drop an open store before its directory, leaving the owner alive when the guard checks quiescence. The shared cache can also take longer than the deadline for a warm trial.

## Decisions

Warm the options before calculating the trial deadline. Own the directory and a handle to any live store in the enclosing frame. Complete cleanup before inspecting outcomes and proceeding to the next trial.

## Integration contract

Use the existing test supervision, explicit memory close, independent store per mode and suite-wide closing guard. Keep the product timeout budgets unchanged.

## Risks / Trade-offs

The cleanup wait can extend an unsuccessful trial. It uses the existing bounded close and prevents subsequent modes from racing earlier owners.
