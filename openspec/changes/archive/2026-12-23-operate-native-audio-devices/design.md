# Design

## Context

Voice uses signed 16-bit mono PCM at 16 kHz. A device may go away or stop issuing callbacks. Opening and closing it may block an event loop.

## Goals / Non-Goals

**Goals:** Open the requested direction explicitly, cap memory, track progress and return only after device cleanup. Exercise native callbacks without a physical microphone.

**Non-Goals:** Controls, recognition, storage, providers and authorizing turns.

## Decisions

- Use maudio's safe typed device API with its pinned miniaudio source and pre-generated bindings. It converts samples and calls system audio services on demand. Avoid extra Linux development headers, a subprocess and a language runtime. Keep the dependency off consumers that do not request audio.
- Limit production contexts to system backends. Native tests select the null backend to drive the same capture and playback callbacks. Keep this choice inaccessible to launch configuration.
- Allocate storage before capture and release the stream before reading results. Fill playback tails with silence. A polled owner measures lack of callback progress independently of the sample values.
- Keep ownership synchronous for an owned worker. Callers display active state before starting. Dropping or finishing closes the device and callback.

## Risks / Trade-offs

Some backends report a generic open failure. Mention both device selection and system access where the code cannot distinguish them. Isolated callbacks verify ownership. Live recording remains a separate user action. Windows-target Clippy uses compile-only C tools and cannot establish native behavior.

## Integration contract

The platform owns the maudio context, device and callback lifetime. Callers exchange signed mono i16 samples at 16 kHz and see progress or fixed errors. Native handles, names and numeric status codes stay inside the adapter. The host selects its default input or output. Only a test may supply the library's null backend. The fixture uses the same stream, callback, stop and drop operations as hardware. No persisted schema, network route or executable discovery is involved.
