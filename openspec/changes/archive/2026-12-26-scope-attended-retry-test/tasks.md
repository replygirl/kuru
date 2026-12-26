# Tasks

## 1. Test the existing behavior

- [x] 1.1 Place both imports inside the closing scope. Run the complete runtime source guard and the original retry test.

## Observed checks

The whole runtime source guard and the non-UUID attended retry both passed on macOS with a prepared private supervisor. The original guard reported the stray imports on Ubuntu and Windows.
