# Third-party notices

Kuru's native search implementation uses the following upstream components
from [BurntSushi/ripgrep](https://github.com/BurntSushi/ripgrep):

- `ignore` 0.4.35
- `grep-matcher` 0.1.10
- `grep-regex` 0.1.15
- `grep-searcher` 0.1.18

Each is licensed under either the MIT License or the Unlicense, at the user's
option. The source distributions retain both license texts; Kuru preserves that
choice and includes this notice with its connector source distribution.

Kuru's offline input sizing embeds `tiktoken-rs` 0.12.2 from
[zurawiki/tiktoken-rs](https://github.com/zurawiki/tiktoken-rs/tree/v0.12.2)
under the MIT License. Its embedded `o200k_base.tiktoken` asset matches the
[OpenAI tiktoken](https://github.com/openai/tiktoken) public asset SHA-256
`446a9538cb6c348e3516120d7c08b09f57c36495e2acfffe59a5bf8b0cfb1a2d`
and carries OpenAI's MIT notice. The MIT terms below apply to these components
as well as to ripgrep's MIT-licensed option.

Kuru's checked snapshot comparisons use [similar 3.3.0](https://docs.rs/crate/similar/3.3.0)
under the [Apache License, Version 2.0](./SIMILAR-LICENSE-APACHE).
This copy matches the pinned source distribution's [LICENSE](https://docs.rs/crate/similar/3.3.0/source/LICENSE).

## MIT License

Copyright (c) 2017 Andrew Gallant
Copyright (c) 2023 Roger Zurawicki
Copyright (c) 2022 OpenAI, Shantanu Jain

Permission is hereby granted, free of charge, to any person obtaining a copy of
this software and associated documentation files (the "Software"), to deal in
the Software without restriction, including without limitation the rights to
use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies
of the Software, and to permit persons to whom the Software is furnished to do
so, subject to the following conditions: The above copyright notice and this
permission notice shall be included in all copies or substantial portions of
the Software. THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND,
EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF
MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO
EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES
OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE,
ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER
DEALINGS IN THE SOFTWARE.

## Unlicense

This is free and unencumbered software released into the public domain. Anyone
is free to copy, modify, publish, use, compile, sell, or distribute this
software, either in source code form or as a compiled binary, for any purpose,
commercial or non-commercial, and by any means. THE SOFTWARE IS PROVIDED "AS
IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT
LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE
AND NONINFRINGEMENT. In no event shall the authors be liable for any claim,
damages or other liability arising from, out of or in connection with the
software or its use.

The local speech processors use [roest-whisper 0.2.0](https://docs.rs/crate/roest-whisper/0.2.0)
and [flite-rs 0.3.1](https://docs.rs/crate/flite-rs/0.3.1) with its US English
language data and the Kal and SLT voices. Their license texts, notices and
data credits accompany [the speech processors](./SPEECH-LICENSES.txt).

The recognition proof expects [Whisper Tiny English, GGML Q5_0](https://huggingface.co/Pomni/whisper-tiny.en-ggml-allquants/resolve/e48392c8bf4f2051e6761a4334fce6b0661b7a3d/ggml-tiny.en-q5_0.bin),
a quantized version of the [OpenAI Whisper](https://github.com/openai/whisper) weights.
Its 29,889,227 bytes have SHA-256
`3d11806c1fec19226f210c5286f58ef8c0e883c8b1f6a8a9c695c3b1fee35ce8`.

Kuru decodes voice attachments with [Symphonia 0.6.1](https://crates.io/crates/symphonia/0.6.1)
and [symphonia-opus 0.1.3](https://crates.io/crates/symphonia-opus/0.1.3).
The installed speech notices include their MPL 2.0 license and a source
link for each unmodified component.
