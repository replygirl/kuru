# Verification

## 1. Receive voice as conversation [critical]

- [x] 1.1 @e2e (agent) Drive the foreground receiver against a local messaging fixture with an authorized recording -> The foreground Telegram fixture transcribed a locally generated recording as “save this for later”. The direct request and independent session export retained the words without caption or audio data.
- [x] 1.2 @integration (agent) Try disabled, unauthorized and malformed media and continue with text -> The disabled receiver and unpaired sender made zero file requests. Malformed input reached no provider. The same receiver then handled valid speech and text.
- [x] 1.3 @e2e (agent) Send a voice attachment with an approval caption during an ask -> With input enabled a recording bearing an approval caption was never fetched while a decision was pending. The typed denial resolved the request and the gateway sent no audio.

## 2. Speak only the settled answer [critical]

- [x] 2.1 @integration (agent) Capture public text and audio for a permitted conversation and compare two speaker labels -> The unit check compared the complete spoken strings for two public speaker numbers. The real process fixture captured a RIFF upload to the paired chat after public text and checked the visible transcript.
- [x] 2.2 @regression (agent) Check duplicate, shortened, cancelled and uncertain sends -> Lost text acknowledgement and duplicate delivery caused no extra audio. A missing upload receipt caused no automatic resend. The reading check omitted partial and replayed replies. Two connector tests passed for cancellation, distinct voices and attachment bounds.
- [x] 2.3 @integration (agent) Verify CLI help, source disclosure, active and disabled modes and documentation -> All three selected foreground tests passed on macOS against loopback services. CLI help showed input and both, status reported the active local processing and the disabled receiver omitted the speech notice. Formatting, host Clippy and docs:check passed. No live messaging accounts were used.
