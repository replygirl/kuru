# Verification

## 1. Local review lifetime [critical]

- [x] 1.1 @regression (agent) expire an earlier timer under an active review and immediately acquire the next review slot -> stale_expiry_cannot_reserve_the_next_review_slot failed at the immediate try_lock with the old timer, then passed with nonblocking cleanup. All 787 ordinary connector tests passed.
- [x] 1.2 @integration (agent) exercise real local inference, idle release, and nonblocking busy handling -> the release-mode local_model_evidence test passed with the pinned model and an empty cache after the idle deadline. The busy and unavailable test also passed.
- [x] 1.3 @eval (agent) run sequential local reviews past the original two minute window -> the same local reviewer code completed 306 sequential inner-band scores in 197.34 seconds with no busy failures or decision timeouts. The earlier run stopped at 121.48 seconds. This local diagnostic used a temporary 16-draft comparison set.
