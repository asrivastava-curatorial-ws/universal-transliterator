# Universal Transliterator

**Type in Roman letters, get proper script in 42 languages, and translate it — on Windows and Linux, offline.**

A two-pane editor for daily use: type on the left (`namaste, mera naam abhisht hai`), get clean,
editable Unicode on the right (`नमस्ते, मेरा नाम अभिष्ट है`). A second two-pane view translates
between English, India's 22 scheduled languages and hundreds of others, with the translation fully
editable. Built for labels, notesheets, exhibit panels, messages and transcripts.

![Universal Transliterator: Hindi, GitHub dark theme](docs/screenshots/hindi-dark.png)

* **All 22 scheduled languages of India** with AI4Bharat's IndicXlit model running on your
  computer, plus an *Exact* ITRANS / IAST mode for precise spelling (great for Sanskrit).
  Casual Hindi just works: `main kahan hoon?` → मैं कहाँ हूँ?
* **Mandarin** (Rime's Pinyin dictionaries, simplified or traditional), **Japanese** (Mozc's
  dictionary, whole-sentence kana–kanji), **Korean**, **Vietnamese (Telex)**, **Arabic**,
  **Persian**, **Hebrew**, **Greek**, **Russian, Ukrainian, Belarusian, Bulgarian, Serbian,
  Macedonian**, **Armenian**, **Georgian**, **Amharic**, **Tigrinya** and **Santali (Ol Chiki)**.
* **Translate** in its own two-pane view: AI4Bharat's **IndicTrans2** for English ⇄ India's
  languages, **M2M-100**, **NLLB-200** or **MADLAD-400** for hundreds more, or any
  **Ollama / LM Studio** chat model. Layout, lists and SRT / VTT subtitle timing are kept, and the
  translation is yours to edit, find and replace, convert to another script, save or export.
* **Spelling and grammar** in both views: 35 Hunspell dictionaries from LibreOffice (Hindi,
  Marathi, Nepali, Sanskrit, Bengali, Assamese, Gujarati, Tamil, Telugu, Kannada, Sinhala, English
  and 23 more) underline mistakes as you type, and **LanguageTool** checks grammar and style for
  English, Tamil, European languages, Arabic, Persian and more — with suggestions, *Add to
  dictionary* and <kbd>F7</kbd> / <kbd>F8</kbd>, all on this computer.
* **Alternatives for every word**: click a word (or press <kbd>Alt</kbd>+<kbd>1…9</kbd>) and
  pick another spelling. Your choices are remembered.
* **Edit the output freely**: fixes you make on the right survive while you keep typing on the left.
* **Keep English as is** with `{braces}`; links and e-mail addresses are kept automatically.
* **Script converter**: Devanagari ⇄ Bengali, Gurmukhi, Gujarati, Odia, Tamil, Telugu, Kannada,
  Malayalam, Sinhala, and romanization to IAST, ISO 15919, ITRANS or simple Roman.
* **One-time downloads, into folders you choose**: install the app, then Setup downloads the typing
  models (about 170 MB, every file checked against its SHA-256), the dictionaries you want and
  LanguageTool, and, if you want translation, IndicTrans2 or another model. An offline computer
  can import them from a folder.
* **Never loses work**: both views are restored on the next start; UTF-8 save, Word (.docx) export,
  find & replace, on-screen keyboards for 31 scripts.
* **Private**: no account, no telemetry. The app goes online only for the downloads you start in
  Setup; typing and translation run on this computer.
* **GitHub dark / light theme** with JetBrains Mono, and Noto fonts built in for India's scripts and
  the others typed here (Chinese, Japanese and Korean use the system's fonts).

| Translate | Spelling and grammar |
|---|---|
| ![Translate](docs/screenshots/translate.png) | ![Spelling and grammar](docs/screenshots/spelling.png) |
| **Japanese** | **Setup** |
| ![Japanese](docs/screenshots/japanese.png) | ![Setup](docs/screenshots/setup.png) |

## Install

From the [latest release](https://github.com/asrivastava-curatorial-ws/universal-transliterator/releases/latest):

| System | Download | Then |
|---|---|---|
| **Windows 10 / 11** (x64) | `Universal.Transliterator_2.1.0_x64-setup.exe` (or the `.msi`) | Run it; no administrator rights needed for the `.exe`. |
| **Linux**, any distribution | `Universal.Transliterator_2.1.0_amd64.AppImage` | `chmod +x` it and run it. |
| **Debian, Ubuntu, Mint** | `Universal.Transliterator_2.1.0_amd64.deb` | `sudo apt install ./Universal.Transliterator_2.1.0_amd64.deb` |
| **Fedora, openSUSE** | `Universal.Transliterator-2.1.0-1.x86_64.rpm` | `sudo dnf install ./Universal.Transliterator-2.1.0-1.x86_64.rpm` |

From a terminal (Linux):

```bash
v=2.1.0
base=https://github.com/asrivastava-curatorial-ws/universal-transliterator/releases/download/v$v
wget "$base/Universal.Transliterator_${v}_amd64.AppImage" "$base/SHA256SUMS"
sha256sum -c SHA256SUMS --ignore-missing
chmod +x "Universal.Transliterator_${v}_amd64.AppImage"
./"Universal.Transliterator_${v}_amd64.AppImage"
```

Windows (PowerShell):

```powershell
$v = "2.1.0"
$setup = "Universal.Transliterator_${v}_x64-setup.exe"
curl.exe -LO "https://github.com/asrivastava-curatorial-ws/universal-transliterator/releases/download/v$v/$setup"
Start-Process ".\$setup"
```

### First start: Setup (once)

The installers are small; the models are downloaded **once, after installing**, into folders you
choose (another drive is fine):

1. **Typing models** → *Download all* (about 170 MB): ONNX Runtime and IndicXlit (Indian languages),
   Rime Pinyin (Mandarin, simplified and traditional), Mozc (Japanese). Each can be downloaded or
   removed on its own. Without them, Indian languages use the exact ITRANS rules, and Korean,
   Vietnamese, Arabic, Russian, Greek and the other rule-based languages work as they are.
2. **Translation** (optional, 2–15 GB) → *Set up translation on this computer*: a private Python
   with PyTorch and IndicTrans2 (or M2M-100, NLLB-200, MADLAD-400, any Hugging Face model) in the
   translation folder; nothing is installed system-wide. Or point Translate at Ollama.
3. **Spelling and grammar** (optional) → *Dictionaries for my languages* (a few MB; all 35 are
   176 MB) and *LanguageTool* (about 310 MB with its own Java; uses about 700 MB of memory while it
   runs).

For a computer without internet, *Download elsewhere…* lists the files (`wget` lines); copy them
over and use *Import from a folder…*. Setup is always in the menu.

## Everyday use

| Do this | How |
|---|---|
| Transliterate / Translate | <kbd>Ctrl</kbd>+<kbd>1</kbd> / <kbd>Ctrl</kbd>+<kbd>2</kbd> |
| Choose a language | <kbd>Ctrl</kbd>+<kbd>L</kbd>, type a few letters, <kbd>Enter</kbd> |
| Switch back to the previous language | <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>L</kbd> |
| Pick another spelling | click the word, then <kbd>Alt</kbd>+<kbd>1…9</kbd> or click an alternative |
| Keep a word in English | `{laptop}` or pick *as typed* from the alternatives |
| AI ⇄ exact ITRANS / IAST; 简 ⇄ 繁; ひらがな ⇄ カタカナ | <kbd>Ctrl</kbd>+<kbd>M</kbd> |
| Translate what you typed | the 文A button on the output pane |
| Translate | <kbd>Ctrl</kbd>+<kbd>Enter</kbd> in Translate |
| Copy the result | <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>C</kbd> or the green **Copy** button |
| Convert script / romanize | <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>K</kbd> |
| Check spelling and grammar now / next mistake | <kbd>F7</kbd> / <kbd>F8</kbd> (click an underlined word for suggestions) |
| All shortcuts | <kbd>F1</kbd> |

Full guide: [docs/USER-MANUAL.md](docs/USER-MANUAL.md) ·
Typing schemes per language: [docs/LANGUAGE-SUPPORT.md](docs/LANGUAGE-SUPPORT.md) ·
[Known limitations](docs/KNOWN-LIMITATIONS.md) · [Changelog](CHANGELOG.md)

### Command line

The same engines work in scripts and pipelines (on Windows, run `universal-transliterator.exe`
from the install folder):

```bash
universal-transliterator --to hi "mera naam abhisht hai"      # मेरा नाम अभिष्ट है
echo "vanakkam" | universal-transliterator --to ta              # வணக்கம்
universal-transliterator --to sa --exact "vasudhaiva kuTumbakam" # वसुधैव कुटुम्बकम्
universal-transliterator --to ja "toukyou eki"                  # 東京駅
universal-transliterator --list-languages
universal-transliterator --install                              # typing models, without the window
universal-transliterator --install spelling grammar             # all dictionaries, LanguageTool
universal-transliterator --spell hi "संग्रहलय"                   # संग्रहलय  संग्राहलय, संग्रहालय, …
universal-transliterator --grammar en "This are a exhibit."      # LanguageTool's findings
universal-transliterator --models                               # what is installed, and where
universal-transliterator --self-test
```

## How it works

```text
Roman pane ─► tokenizer ─► engine per word ─► learned choices ─► 3-way merge ─► output pane
             ({braces},   IndicXlit (ONNX Runtime, own process)    (keeps your
              links)      ITRANS/IAST rules · Pinyin · Mozc          manual edits)
                          Korean / Telex / Ge'ez / tables

Translate:  text ─► lines and sentences ─► IndicTrans2 / M2M-100 / NLLB / MADLAD (local server)
                                            or an OpenAI-compatible chat server ─► editable pane

Proofing:   pane text ─► Hunspell dictionaries (spellbook, in the app) ─┐
                     └─► LanguageTool (local server, own Java) ─────────┴─► underlines and bar
```

Tauri 2 (Rust) with a Preact window. The conversion engines are Rust crates; the Mandarin and
Japanese converters read Rime's and Mozc's open dictionaries with pure-Rust code, so nothing needs a
system library. Translation models and LanguageTool run in servers on 127.0.0.1 that the app starts
and stops. See
[architecture](docs/ARCHITECTURE.md), [test report](docs/TEST-REPORT.md) and
[privacy and network](docs/PRIVACY-AND-NETWORK.md).

## Build from source

Windows (with Rust, Node 22, pnpm and the Visual Studio C++ build tools) or Linux (with Rust,
Node 22, pnpm and the WebKitGTK packages):

```bash
pnpm install
pnpm tauri build          # Windows: .exe and .msi; Linux: .deb, .rpm and .AppImage
```

Details: [BUILDING.md](BUILDING.md). Updating GitHub and publishing a release: [PUBLISHING.md](PUBLISHING.md).

## Licence

Universal Transliterator is free software under the GNU GPL v3 or later ([LICENSE](LICENSE)).
Code from [Benchtop](https://github.com/asrivastava-curatorial-ws/benchtop) (MIT, same author) is
used for the model downloads, the IndicXlit worker and the translation setup. Downloaded models and
data keep their own licences: IndicXlit and IndicTrans2 (MIT), ONNX Runtime (MIT), Rime data
(Apache-2.0 and LGPL-3.0), Mozc data (BSD-3-Clause, IPAdic licence), M2M-100 (MIT), NLLB-200 (CC BY-NC 4.0), MADLAD-400
(Apache 2.0), LibreOffice's dictionaries (each its own free licence), LanguageTool (LGPL-2.1+) and
Eclipse Temurin (GPL-2.0 with the Classpath Exception); fonts are Noto and JetBrains Mono
(SIL OFL 1.1). See
[docs/THIRD-PARTY-LICENSES.md](docs/THIRD-PARTY-LICENSES.md).
