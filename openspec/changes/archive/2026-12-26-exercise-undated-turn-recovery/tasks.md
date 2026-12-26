# Tasks

## 1. Verify the stored formats

- [x] 1.1 Verify the old primary row advances to additions, the channel row keeps its source and format, and neither gains a date or loses the original message.
- [x] 1.2 Check the new admission time in Unix milliseconds and confirm a repeated receipt preserves it.
- [x] 1.3 Run the selected real-memory checkpoint cases and record the results.

## Evidence

On macOS, all four selected `kuru-memory` tests passed against managed Dolt. The new fixture inserted each undated pending row, then exercised interruption, added input, stale generation rejection and settlement. The original row advanced to additions, the channel row kept its attribution, and both retained their question without acquiring a timestamp. Fresh, channel and sealed admissions had times within the observed Unix millisecond window and preserved them on repeat.
