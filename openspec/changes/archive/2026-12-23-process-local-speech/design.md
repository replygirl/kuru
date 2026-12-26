# Design

## Context

The connector layer owns speech recognition and synthesis. The existing platforms include ARM and x86 with Windows MSVC. New dependencies must use exact registry releases and must work on a machine without a language runtime, model download or separate audio program.

## Goals / Non-Goals

**Goals:** Turn bounded mono PCM into editable text, synthesize provided public text, expose a cancellation boundary and fail clearly on unusable input. Keep CPU-heavy work synchronous for owners to dispatch away from the async executor.

**Non-Goals:** This stage does not open hardware, choose a chat speaker, ship an application entry point, alter credentials or supply any alternative runtime for tool selection.

## Decisions

- Select portable registry releases of roest-whisper and flite-rs. The smaller Whistle model's registry binding excludes MSVC, and the independent Rust reader has no registry release. The selected engines avoid native binary downloads and bring no runtime services.
- Use a pinned Tiny English GGML Q5_0 input. In the two-voice fixture, the English model recognized words the multilingual model missed at the same quantization and size. Verify length and SHA-256 before handing the model to the reader. Its path-only loader receives a private short-lived copy of the public model and never receives recorded audio by path.
- Keep the default voice and one distinct speaker. Synthesis works a bounded segment at a time so a caller can stop before further playback. The host owns ordering, caption labels and speech-source selection.

## Integration contract

Input is signed 16-bit mono PCM at 16 kHz. The host passes an explicit cancellation check. The connector either returns a bounded result or a fixed failure. No transfer, configuration lookup, storage of audio or selection of another provider occurs. A model-dependent test consumes only a named local input. A follow-up adds ordinary package preparation and installed checks.

## Risks / Trade-offs

- Recognition may invent words in silence or mishear input. Reject empty or silent input. A host must place the result in an editable draft, with no implicit submission or approval.
- Decoding is expensive. Limit parallel work and support cooperative cancellation. Verify the packaging budget before exposing this path.
- Model licensing and notices differ across assets. Keep them with the pinned dependencies and expose their text to the packaging consumer.
