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
| spellbook (Hunspell dictionary reader, from the Helix editor) | MPL-2.0 | Unmodified crate; its source is on crates.io |
| Rust crates (reqwest, rustls with ring, ort, tokio, serde, zip, sha2, flate2, tar, encoding_rs, unicode-segmentation…) | MIT / Apache-2.0 / BSD / ISC and similar permissive terms | See `Cargo.lock` |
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
| LanguageTool 6.8 (standalone) | LGPL-2.1-or-later; its bundled libraries under their own free licences (listed in the download's `third-party-licenses` folder) | languagetool-org, via Maven Central |
| Eclipse Temurin 21 JRE | GPL-2.0 with the Classpath Exception | Adoptium |

### Spelling dictionaries

From [LibreOffice's dictionaries repository](https://github.com/LibreOffice/dictionaries) at commit
`79195b017e6d70151337856c59e7d13d311d6630`. Each folder there holds the dictionary's own licence
and readme.

| Dictionary | Licence | Folder |
|---|---|---|
| Hindi | GPL-2.0-or-later | `hi_IN` |
| Marathi | GPL-2.0 | `mr_IN` |
| Nepali | LGPL-2.1 | `ne_NP` |
| Sanskrit | GPL-2.0 (as given by its author) | `sa_IN` |
| Bengali | GPL-2.0 | `bn_BD` |
| Assamese | GPL-3.0 | `as_IN` |
| Gujarati | GPL | `gu_IN` |
| Tamil | MPL-1.1 | `ta_IN` |
| Telugu | GPL-2.0-or-later | `te_IN` |
| Kannada | GPL-2.0-or-later | `kn_IN` |
| Sinhala | GPL-3.0 | `si_LK` |
| English (UK) | LGPL-2.1 (Marco Pinto) | `en` |
| English (US) | BSD-style (SCOWL) | `en` |
| Arabic | GPL-2.0, LGPL-2.1 or MPL-1.1 | `ar` |
| Persian | Apache-2.0 | `fa_IR` |
| Hebrew | AGPL-3.0-or-later | `he_IL` |
| Greek | GPL-2.0, LGPL-2.1 or MPL-1.1 | `el_GR` |
| Russian | BSD-style (A. Lebedev) | `ru_RU` |
| Ukrainian | MPL-1.1 | `uk_UA` |
| Belarusian | CC BY-SA 4.0 or LGPL-3.0 | `be_BY` |
| Bulgarian | GPL-2.0 | `bg_BG` |
| Serbian (Cyrillic) | LGPL-3.0, MPL-2.0 or GPL-3.0 | `sr` |
| Korean | GPL-3.0 | `ko_KR` |
| Vietnamese | GPL-2.0 | `vi` |
| German | GPL-2.0 or GPL-3.0 | `de` |
| French | MPL-2.0 | `fr_FR` |
| Spanish | GPL-3.0, LGPL-3.0 or MPL-1.1 | `es` |
| Italian | GPL-3.0 | `it_IT` |
| Portuguese (Portugal) | BSD or CC BY 3.0 | `pt_PT` |
| Portuguese (Brazil) | LGPL-3.0 or MPL-1.1 | `pt_BR` |
| Dutch | BSD-3-Clause or CC BY 3.0 | `nl_NL` |
| Polish | GPL, LGPL, MPL, Apache or CC BY-SA | `pl_PL` |
| Turkish | MPL-2.0, LGPL-2.1 or GPL-2.0 | `tr_TR` |
| Indonesian | LGPL-3.0 | `id` |
| Swahili | LGPL | `sw_TZ` |

When a dictionary is installed, the app writes a cleaned-up copy (`dictionary.aff`,
`dictionary.dic`: converted to UTF-8, with affix counts and broken conditions mended) into its
folder. The copies keep the original's licence.

The compiled dictionaries (`zh-hans.utdict`, `zh-hant.utdict`, `ja.utdict`) are made on the user's
computer from the downloaded files and keep those files' licences.
