# Verification

## 1. Bounded image preparation [critical]

- [x] 1.1 @integration (agent) inspect the updated dependency closure and run the bundle key guard -> Cargo retained the existing locked packages and added the pinned image 0.25.10 closure with only gif, jpeg, png and webp enabled. Reviewed feature trees for flate2 and simd-adler32. PNG uses the existing default flate backend and a distinct miniz_oxide version. Both real bundle key and mutation checks passed after recording fdeflate and png as compression dependents.
- [x] 1.2 @integration (agent) exercise actual codecs and malformed sources -> Three native tests decoded PNG, JPEG, WebP and static GIF to inspectable pixels, removed trailing data and verified 4096 by 32 became 2048 by 16 with original dimensions retained. Oversized files, a declared oversized GIF canvas, a second frame, unrecognized bytes and damaged PNG failed locally without echoing input.

## 2. Subscription encoder [critical]

- [x] 2.1 @eval (agent) record real loopback subscription requests with image messages and tool results across pending calls -> Real loopback subscription requests preserved the order and exact URLs of user and successful tool images over two subsequent function hops. A second actor received no image. A fake image-shaped opaque response stayed untouched and a normal tool array remained text. Demo and API-key refusals held.
- [x] 2.2 @integration (agent) exercise independent model, count, payload and context refusals with synthetic credentials -> A synthetic subscription catalog with explicit text-only modalities, an image denial, a one-image maximum and a smaller payload cap produced distinct local errors. The 1,501st tiny image, a too-small context window, damaged data with a valid header, privileged roles and a failed tool carrying pixels all refused before inference. An unknown model without image metadata succeeded.
- [x] 2.3 @eval (agent) compare effective sizing for mixed history, native continuation and text -> The local 256 by 256 image fit its 8,192-token window with 64 visual tokens although its encoded length as prose would exceed the window. Both first and continued final byte counts matched the exact transmitted JSON. A failed narrow-window continuation retained its pending images for the next valid call. All 105 selected provider and codec cases passed.

## 3. Compatibility and documentation

- [x] 3.1 @integration (agent) run relevant regression tests, Clippy and typechecks, docs, format and CoSpec checks -> All nine focused media checks passed on macOS after adding EXIF orientation and exact aggregate budget coverage. The broader 105-case provider and codec pass, both release bundle key checks, connector native and Windows-target Clippy, core native Clippy, both typechecks, formatting and docs build, links and content checks passed. No live subscription request was made. Native Linux and Windows execution and coverage remain CI evidence. User attachment entry points and durable acceptance are separate follow-ups.

## Integration checks on 2026-12-26

The full-canvas still GIF regression passed alongside the image conversion and subscription request checks on macOS. Conversation delivery is tested with the separate runtime image changes.
