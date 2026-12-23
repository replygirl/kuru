# Verification

## 1. Schedule the runner's actual package selection [critical]

- [x] 1.1 @integration (agent) Exercise the Git-backed PR fixtures -> Passed in the repository fixture. The previous planner grouped a 201-test fallback with another package. The new plan isolates that owner and a 200-test deletion fallback. A matched edit stays grouped. The filter fixture, tooling, repository and format checks passed.
- [x] 1.2 @runtime (agent) Run the actual planner on the original interactive-login PR trees -> Ran pr-checks.sh on c6074ae9 through 3420bbf9. It scheduled the same four packages on all three native hosts, with memory and TUI in separate workers. At 56f246af the new identity cases replaced the memory fallback and the plan grouped memory with connectors and runtime. Hosted execution remains pending.
