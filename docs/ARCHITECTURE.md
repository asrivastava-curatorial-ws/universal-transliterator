# Architecture

Universal Transliterator 2 is a Tauri 2 desktop app. One executable holds the window's back end,
the conversion engines, the command line and the IndicXlit worker; the window is a Preact page
served from inside the executable.

```text
┌──────────────────────── window (src/, Preact + TypeScript) ────────────────────────┐
│ App: header, view tabs, language picker, menu, status bar, dialogs, Setup          │
│ Transliterate: Roman editor │ output editor (highlights, find, keyboard, convert)   │
│ Translate:     source editor │ translation editor (plan → batches → rebuild)        │
└───────────────┬───────────────────────────────────────────────┬────────────────────┘
                │ invoke / events (ut://xlit, ut://models, …)    │ translate_request
┌───────────────▼────────────── src-tauri (Rust) ───────────────▼────────────────────┐
│ commands.rs   render · alternatives · choose · files · session · models · folders  │
│ pipeline.rs   Converter: tokens → engine per word → learned → merge                 │
│ ai/           XlitClient ⇄ worker process (same exe, --ai-worker) running ort       │
│ models.rs     Store: download (2 addresses, SHA-256), unpack, compile, import       │
│ indic.rs      translation setup (uv, Python, PyTorch, models) and server lifecycle │
│ store.rs      settings, session, learned choices; atomic private writes            │
│ cli.rs        --to, --install, --import, --models, --self-test                     │
└──────┬─────────────┬──────────────┬──────────────┬─────────────────────────────────┘
       │             │              │              │
  crates/text   crates/transliteration   crates/pinyin   crates/kana   crates/keyboards, export
  merge, tokens  rules, ITRANS/IAST,     Rime dicts →    Mozc dict +
                 script converter        utdict, Viterbi  connection → utdict, Viterbi
```

## Typing

Each change in the Roman pane is sent with the previous automatic output (`base`) and what the
output pane holds now (`ours`). `pipeline::Converter::render` tokenizes the Roman text (keeping
`{braces}`, links and e-mail addresses), converts each word with the language's engine, applies
learned choices, and returns the new automatic output. `ut_text::merge3(base, ours, new)` keeps the
user's edits; `ut_text::minimal_edit` turns the result into one replacement, which the window
applies with `setRangeText` so the caret and selection in the output stay where they are. Word
spans come back as UTF-16 ranges for highlighting and alternatives.

| Engine | Where | Data |
|---|---|---|
| IndicXlit (21 Indian languages) | `ai/xlit.rs` (beam search, from Benchtop) in a worker process | ONNX Runtime library and the model, from the models folder |
| Exact ITRANS / IAST, Korean, Telex, Arabic, Persian, Hebrew, Cyrillic, Greek, Armenian, Georgian, Ge'ez, Ol Chiki | `crates/transliteration` | built in |
| Mandarin | `crates/pinyin`: syllable lattice over the dictionary's codes, unigram costs, K-best | `zh-hans.utdict` / `zh-hant.utdict`, compiled from Rime's dictionaries |
| Japanese | `crates/kana`: romaji → kana (Mozc's table), Viterbi over Mozc's dictionary with its connection costs; loanword katakana nodes | `ja.utdict`, compiled from Mozc's files |

IndicXlit answers arrive asynchronously: the word shows its Exact reading, the worker's answer is
stored in the shared `Neural` cache, and a `ut://xlit` event makes the window render again. The
worker is the app's own executable started with `--ai-worker`; it loads ONNX Runtime dynamically
(`ort` with `load-dynamic`), so the app starts and runs without it.

## Model store

`models.rs` lists each item's files with their sizes, SHA-256 sums and addresses (the original and
Benchtop's `models-v1` mirror). Installing downloads into `.partial/`, resumes from verified
partial files, checks every sum, unpacks wheels and archives, compiles dictionaries, then writes an
`.installed` marker with the format version and sums. Import from a folder runs the same checks on
files found there. Progress is reported as `ut://models` events (and on standard error from the
command line).

## Translation

The window cuts the text into pieces (`lib/translate.ts`, from Benchtop): one per line, long lines
by sentence, keeping blank lines, indentation, list markers and headings; subtitles by cue, keeping
their times. Batches go to an OpenAI-compatible chat endpoint through the `translate_request`
command (the window itself has no network access; loopback only unless allowed in Preferences).
The request carries the pieces both as a chat prompt and in a `benchtop` field that the app's own
server reads, so the same request works with Ollama and with the local models.

`indic.rs` (from Benchtop) sets up the local server: uv (pinned, checked), a private Python
3.10–3.12, PyTorch (CPU or CUDA), Transformers and the chosen models in the translation folder, and
runs `scripts/indictrans2-server.py` on 127.0.0.1. The server is started on demand, watched, and
stopped with the app.

## Files

Settings (`settings.json`), the session (`session.json`, both views) and learned choices
(`learned.json`) are written atomically (temporary file and rename), readable only by the user on
Unix. Settings from 1.x are read (snake_case keys are accepted). Folders: see the user manual.

## Packaging

`tauri.conf.json` builds NSIS and MSI installers on Windows (WebView2 bootstrapper) and AppImage,
`.deb` and `.rpm` on Linux. `.github/workflows/release.yml` builds them with `tauri-action` on a
tag, attaches them to a draft release, verifies all five, adds the source archive and
`SHA256SUMS`, and publishes.
