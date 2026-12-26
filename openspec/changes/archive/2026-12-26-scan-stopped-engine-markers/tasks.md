# Tasks

## 1. Test the existing behavior

- [x] 1.1 Exercise a synthetic marker after exit and prove that copying still refuses the source.
- [x] 1.2 Run the contract checks and the real owner termination, sealed history and reopen fixture.

## Observed checks

Windows job 160650474769 stopped at `data/.dolt/sql-server.info`. The focused macOS fixture reproduced the same refusal with a synthetic marker. The corrected scan returned one exact hit and the checked copy refused that same tree. All three engine contract unit tests and `existing_storage_requires_the_real_owner_and_keeps_its_history` passed with the prepared Dolt supervisor on macOS. The latter reaps the owner, proves quiescence, scans sealed contents, then reopens live and candidate records. Native Windows execution remains with CI.
