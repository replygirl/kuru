# Verification

## 1. Constrain supported schemas [critical]

- [x] 1.1 @regression (agent) Exercise both native wire formats before implementation -> The initial connector test binary returned 101 for both new tests. The two HTTP fixtures saw null at the expected native reply path while the catalog explicitly advertised support.
- [x] 1.2 @integration (agent) Record HTTP bodies after discovery and compare their sizes with offline estimates -> Both formerly failing calls passed. Each adapter sent the original eligible schema, kept the effort and tool settings, omitted the duplicate schema prompt and measured exactly the bytes captured by its HTTP fixture.
- [x] 1.3 @integration (agent) Exercise strict tools alone, missing or stale support and incompatible schemas -> All three advertised_answer HTTP cases passed. Different models, strict tools alone, a refreshed negative advertisement and incompatible schemas used guidance, schema-free calls omitted the format, and an invalid Messages request produced one redacted failure without retry.

## 2. Check the answer end to end [critical]

- [x] 2.1 @e2e (agent) Run the real headless command with an isolated Messages endpoint and checked schema -> The first fixture used a relative schema beneath -C and correctly failed preflight with exit 2. With its explicit fixture path, the CLI returned matched and exit 0 for the requested integer, then mismatch and exit 4 for an integer returned against a string schema. Both correction calls carried the native schema without tools. Private calls had neither the native field nor schema guidance.
- [x] 2.2 @integration (agent) Check existing answer, tool and provider contracts together with user references -> 37 distinct macOS passes across 27 connector cases (Messages, Chat and strict schemas), four headless answer cases and six trust cases after the fixture correction. The advertised_answer rerun passed all four new tests. Formatting, host Clippy with warnings denied, docs build, links, lint and repository metadata passed. The two opt-in live server cases were skipped because no endpoint, model or real key was supplied. Cross-platform and coverage runs belong to CI.
