# Third-party components and licences

New Universal Transliterator code is GPL-3.0-or-later. It does not relicense the items below.
Exact versions of every Rust and npm package are in `Cargo.lock` and `pnpm-lock.yaml`;
`scripts/generate_sbom.py` writes an SPDX 2.3 inventory of the Rust packages.

## In the installers

| Component | Licence | Notes |
|---|---|---|
| Tauri 2 and its plugins (dialog, clipboard manager, window state, single instance) | MIT OR Apache-2.0 | The app shell |
| Preact | MIT | The window |
| JetBrains Mono | SIL OFL 1.1 | UI and Roman text |
| Google Noto fonts: Sans Devanagari, Bengali, Gurmukhi, Gujarati, Oriya, Tamil, Telugu, Kannada, Malayalam, Sinhala, Hebrew, Armenian, Georgian, Thai, Ethiopic, Ol Chiki, Meetei Mayek, Myanmar, Khmer; Naskh Arabic; Nastaliq Urdu | SIL OFL 1.1 | Via the Fontsource packages |
| Code from Benchtop (model downloads, IndicXlit worker and beam search, translation setup and server, translation helpers, icons) | MIT | Same author; marked in each file |
| Mozc `romanji-hiragana.tsv` (romaji table, in `crates/kana`) | BSD-3-Clause | google/mozc |
| Rust crates (reqwest, rustls with ring, ort, tokio, serde, zip, sha2, flate2, tar…) | MIT / Apache-2.0 / BSD / ISC and similar permissive terms | See `Cargo.lock` |
| WebView2 (Windows, from the system) / WebKitGTK (Linux, from the system or the AppImage) | Microsoft terms / LGPL-2.1+ | Not part of the app's own code |

## Downloaded once in Setup (not in the installers)

| Item | Licence | Source |
|---|---|---|
| ONNX Runtime 1.22.0 | MIT | Microsoft, PyPI `onnxruntime` wheels |
| IndicXlit model (encoder, decoder, vocabulary) | MIT | AI4Bharat IndicXlit, as converted to ONNX for Universal Transliterator 1.2 |
| Rime `pinyin_simp` dictionary | Apache-2.0 | rime/rime-pinyin-simp |
| Rime `luna_pinyin` dictionary and `essay` word frequencies | LGPL-3.0 | rime/rime-luna-pinyin, rime/rime-essay |
| Mozc dictionary (`dictionary00–09.txt`), `connection_single_column.txt`, `id.def` | BSD-3-Clause (Mozc); IPAdic licence (NAIST, ICOT); Okinawa dictionary in the public domain | google/mozc `src/data/dictionary_oss` |
| uv (installs the private Python) | MIT OR Apache-2.0 | astral-sh/uv |
| Python (python-build-standalone, when the computer has no 3.10–3.12) | PSF and bundled-library licences | astral-sh/python-build-standalone |
| PyTorch, Transformers, SentencePiece, IndicTransToolkit and their dependencies | BSD, Apache-2.0, MIT | PyPI / download.pytorch.org |
| IndicTrans2 distilled 200M models (en-indic, indic-en) | MIT | AI4Bharat on Hugging Face |
| M2M-100 418M | MIT | Meta on Hugging Face |
| NLLB-200 distilled 600M | CC BY-NC 4.0 (non-commercial) | Meta on Hugging Face |
| MADLAD-400 3B | Apache-2.0 | Google on Hugging Face |

The compiled dictionaries (`zh-hans.utdict`, `zh-hant.utdict`, `ja.utdict`) are made on the user's
computer from the downloaded files and keep those files' licences.
