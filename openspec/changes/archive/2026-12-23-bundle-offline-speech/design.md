# Design

## Context

The speech engines and synthesis data are pinned workspace dependencies. The recognizer needs about 30 MB of additional weights. The delivery preparation helper already owns bounded streaming, validation and private atomic publication of build inputs. Application builds already run a target-specific build script.

## Goals / Non-Goals

**Goals:** Carry the same verified model on every target, keep offline and mirror builds possible, and make the installed proof useful without recording audio.

**Non-Goals:** No user model search path, online fallback, user recording, voice selection, hardware activation, authentication, runtime download or another package manager.

## Decisions

- Give the connectors package a preparation task for one platform-neutral object. Reuse the delivery helper, private build mirror and digest-addressed layout. Keep memory-only and delivery-only builds independent.
- Verify the local file by identity, size and digest in the application build. Copy those exact bytes into Cargo output. Embed them directly and retain the recognition engine's independent pin at load time.
- Provide explicit offline voice checks and licence display before configuration capture. No routine startup loading, hashing or synthesis.
- Transfer the verified object with the existing CI bundle inputs and re-import it on the receiving host. Preserve native runner permissions and the existing package budgets.

## Integration contract

Use the fixed revision and path for the upstream quantized Whisper tiny.en model. Accept only the pinned number of bytes and digest. An administrator may provide the same object locally. The build never trusts upstream headers, filenames or tags as content proof. The model is input data only.

## Operational surface

**Owner and entry points.** The connectors task stages the object with the independent delivery helper. The application build reads local files only. Native CI jobs recheck the input using the same task. No runtime credential or CI deployment permission is added.

**Failure and recovery.** Refuse missing, unsafe, corrupt or oversized inputs. Repair the private build cache or use a clean mirror with a verified local import. A check failure after installation leaves typed usage available.

## Risks / Trade-offs

The added bytes affect packaging, linker memory and cold cache costs. Verify final archive and executable size against existing limits, and load the model only on explicit request. Do not weaken current bootstrap, release or coverage checks.
