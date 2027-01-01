# Verification

## 1. Comparable trials [critical]

- [x] 1.1 @integration (agent) Drive the same coding and memory fixtures through the real runtime in all modes with a deterministic peer -> Both isolated tasks passed in each of six modes with scripted completions and actual tools and memory. The runtime cleanup guard passed and eval:harness completed its four offline tests in 35.96 seconds.
- [x] 1.2 @regression (agent) Feed bad effects and missing evidence to the verifier -> The grade checks rejected swapped facts, an unrelated fact, a guessed identifier, missing tools, incomplete turns, an altered control and an unchanged bug. The existing failure fixture reopened after both early return and deadline.

## 2. Provider and workflow boundaries [critical]

- [x] 2.1 @integration (agent) Exercise successful and refused Flex calls with a loopback service -> Four connector tests passed, including real HTTP for Flex parameters and metering, two read results delivered in reverse order, no retry on HTTP 429, and rejection of an unexpected tier, tools, usage, model or request size.
- [x] 2.2 @runtime (agent) Run the workflow preparation and attempt a dispatch outside trusted main -> The same mise preparation and jq selection found exactly one runtime test executable, listed the ignored test and confirmed its manual-main refusal locally. Cargo.lock and mise.lock stayed clean.
- [x] 2.3 @regression (agent) Run the existing evaluation tasks, lint and repository checks -> Both offline eval tasks passed. Clippy passed for both packages on the host and Windows target. Repository, tooling and docs checks passed. Development docs include the same-model public reference and task and effort differences.

## 3. External observations

- [~] 3.1 @eval (agent) Execute the reviewed workflow after merge -> defer: the authorized run requires the merged main workflow and dedicated Actions secret. Record results and costs separately from fixture checks.
