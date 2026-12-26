# Verification

## 1. Terminal controls [critical]

- [x] 1.1 @regression (agent) Move and scroll during recording and recognition, then edit -> pointer activity preserves the in-flight operation while an edit still discards it
- [x] 1.2 @regression (agent) Press cancel while playing during work or a review -> the first press only stops audio and the remaining action stays available
- [x] 1.3 @regression (agent) Queue a settled reply while unfocused and behind a modal -> playback waits, then starts in order and active playback still stops on focus loss
- [x] 1.4 @e2e (agent) Drive the native terminal through a fixture recording and playback with another request pending -> the draft remains editable and the pending turn survives stopping audio
- [x] 1.5 @e2e (agent) Open the bindings editor during fixture playback -> the editor returns to a usable terminal with audio stopped

## 2. Compatibility

- [x] 2.1 @integration (agent) Exercise the speech controller, host and Windows Clippy, type checking, documentation and static checks -> focused cases and checks pass

## Evidence

On macOS arm64 the focused application run used the package-prepared memory supervisor with `KURU_TEST_SUPERVISOR_PREPARED=1 mise exec -- cargo test -p kuru --locked --all-features --lib --test terminal -- ui::voice:: queue::voice:: queue::keybindings::native_personal_keys_open_the_defaults_once_and_require_a_restart queue::plain::native_plain_voice_announces_changes_and_respects_the_personal_toggle`.

Before the fix three of ten unit cases failed. Pointer motion returned the recording to idle, the controller passed Esc through while busy, and a new reply disappeared on an unfocused frame. The unit target stopped the run before terminal cases.

After the fix all 10 unit cases passed. The three new cases exercised both recording states, the busy and instruction-review paths, Ctrl+C fallthrough, queue order behind both blockers and active focus loss.

All five native PTY cases passed. The fullscreen draft survived pointer traffic and retained its edit, approval and export behavior. While another provider response was held, Esc stopped playback without withdrawing that turn. The terminal then painted a draft after losing focus, received the held response, waited for focus to return, started playback and returned from the external keybindings editor with the speaker stopped. In plain mode the same stop key left a numbered approval open until a separate denial, with no file written.

The fixture devices provide a fixed draft and keep playback active until cancellation. Native terminal requests go to a loopback fixture, and the bindings editor operates only on a temporary personal directory. No live microphone, speaker, sign-in or hosted service participated. Windows ConPTY and Linux terminal execution remain native CI work on their own hosts.

Application Clippy passed on the host and x86_64-pc-windows-msvc with all targets, all features, locked dependencies and warnings denied. The host check, tooling lint, code format, documentation checks and managed CoSpec check passed.
