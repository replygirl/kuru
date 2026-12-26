# Design

## Context

A native transfer test fails when the pixel data immediately follows a V4 header containing channel masks. The pinned BMP decoder reads masks from that header and in headerless mode also skips twelve bytes after it. The ordinary 40-byte Windows header does store its masks after the header. The [Windows header descriptions](https://learn.microsoft.com/en-us/windows/win32/gdi/bitmap-header-types) distinguish these formats.

## Decisions

Handle the compact embedded-mask layout at the private DIB boundary. Preserve the mask values and let the bounded decoder check dimensions, allocation, channels and pixels. Keep the ordinary 40-byte path and the separate file allowlist. Exercise the byte layout on every host using an encoded BMP and a known original picture, without opening a native clipboard.

## Risks / Trade-offs

Misplacing the pixel offset can shift rows or reveal padding as pixels. Check actual colors and scaling, a truncated transfer and existing unmasked and masked desktop controls. No changes to desktop acquisition, other codecs, or upload policy.

## Integration contract

Only the native clipboard path supplies DIB bytes to the connector. An isolated platform test owns the private clipboard on Windows. The portable codec test constructs its own bytes.
