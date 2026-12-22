# Test report: 2.0.0

Built and tested on Ubuntu 24.04 (x86-64, 2 cores, no GPU) with Rust 1.97.0 and Node 22, on
22 December 2026. GitHub Actions repeats the checks on Ubuntu 22.04 and Windows (`ci.yml`) for
every push.

## Automated

| Check | Result |
|---|---|
| `cargo fmt --all -- --check` | clean |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` (Linux) | clean |
| `cargo clippy … -- -D warnings` for Windows (`x86_64-pc-windows-gnu`, std built from source) | clean |
| `cargo test --workspace --locked` | 93 passed: app 29, transliteration 39, text 7, pinyin 7, kana 6, export 3, keyboards 2 |
| `pnpm typecheck` | clean |
| `pnpm test` (vitest) | 22 passed: translation planning, subtitles, batching, language tables, script detection, fonts, find |
| `universal-transliterator --self-test` (release, all models installed) | passed: 31 keyboards, 7 rule engines, script converter, romanization, merge, romaji, IndicXlit, Mandarin, Japanese, storage, Word export |

## Downloads (real network)

`universal-transliterator --install` in a clean profile downloaded, checked (SHA-256), unpacked and
compiled all five items in 28 s: ONNX Runtime (21 MB installed), IndicXlit (47 MB), Mandarin
simplified (1.7 MB table), traditional (15 MB), Japanese (64 MB table). *Download all* in Setup did
the same with progress bars, and the language picker's *needs setup* marks and the header's
*Set up* button disappeared as each item finished. The translation setup downloaded uv and created
the private Python environment; the PyTorch step could not run here because the sandbox blocks
`download.pytorch.org` and `huggingface.co`, and the window showed that error with advice (the
same code is Benchtop's released translation setup).

## Window (release AppImage, under Xvfb)

* First start opens Setup; *Skip for now* / *Start typing*; Setup from the menu later.
* Hindi: `namaste! mera naam abhisht srivastava hai. main bengaluru ke {VITM} sangrahalay mein kaam
  karta hoon. aap kaise hain? sab thik hai na?` → `नमस्ते! मेरा नाम अभिष्ट श्रीवास्तव है. मैं बेंगलुरु के
  VITM संग्रहालय में काम करता हूँ. आप कैसे हैं? सब ठीक है ना?`; alternatives for `na` (ना न एनए ने न्,
  *as typed*), Alt+2 picks and remembers.
* Fast typing (20 ms per key) of a new 13-word sentence: every word in IndicXlit's spelling within
  about a second of the last key (newest words are asked for first; words typed on the way to a
  longer word are dropped from the queue).
* Kannada, Japanese (`私はバンガロールの科学博物館で働いています。毎日沢山の人が来ます。` with phrase
  alternatives), Mandarin simplified (`你好，世界！我想去北京看故宫。西安很漂亮。`).
* Language picker search and recent languages; Ctrl+Shift+L back to the previous language; AI /
  Exact, 简体 / 繁體 and ひらがな / カタカナ switches.
* On-screen keyboards (Japanese romaji, Kannada with vowel signs), stacked panes, light and dark
  themes, Preferences, find and replace bar, Convert script (Kannada → IAST preview; Hindi →
  IAST *Replace the output*), Ctrl+Z / Ctrl+Shift+Z in the output pane.
* Translate: a stand-in OpenAI-compatible server on 127.0.0.1:11434 answered for a *Chat model*;
  three paragraphs English → Hindi kept their blank lines; Ctrl+Enter, progress and the summary
  line; Kannada output sent from Transliterate arrived with *From: Kannada*; the translation pane
  was edited by hand.
* Restart: both views, the language, the theme and the layout came back.

## Command line timings (release build)

| Input | Time (including loading) |
|---|---|
| 24-word Hindi paragraph, IndicXlit | 1.1 s |
| Japanese sentence, Mozc dictionary | 0.09 s |
| Mandarin phrase, Pinyin dictionary | 0.04 s |
| Full self-test | 0.5 s |

## Not tested here

* The Windows installers and the app on Windows: the code is type-checked and linted for Windows
  here, and the GitHub Actions jobs build, test and package it on `windows-latest`.
* Translation with IndicTrans2, M2M-100, NLLB-200 or MADLAD-400 (their downloads are blocked in
  this sandbox); the setup and server come unchanged from Benchtop.
