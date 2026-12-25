# Building Universal Transliterator

Universal Transliterator 2 is a [Tauri 2](https://v2.tauri.app/) app: Rust engines and commands
(`src-tauri/`, `crates/`) with a Preact window (`src/`). The same source builds the Windows and
Linux installers. GitHub Actions builds the released installers (see
[PUBLISHING.md](PUBLISHING.md)); this page is for building them yourself.

## What you need

| | Windows 10 / 11 | Linux (Ubuntu 22.04 or later, Debian 12, Fedora 39…) |
|---|---|---|
| Rust | [rustup](https://rustup.rs/) (stable, 1.94 or newer) | [rustup](https://rustup.rs/) |
| C/C++ tools | Visual Studio 2022 Build Tools, "Desktop development with C++" | `build-essential` (or `gcc`) |
| Node.js | 20.19 or newer (22 recommended) | 20.19 or newer (22 recommended) |
| pnpm | `corepack enable` (uses the version in `package.json`) | `corepack enable` |
| Web view | WebView2 (built into Windows 10 / 11) | WebKitGTK 4.1 (packages below) |

Linux packages (Debian / Ubuntu):

```bash
sudo apt update
sudo apt install -y --no-install-recommends build-essential curl file patchelf \
  libwebkit2gtk-4.1-dev libgtk-3-dev librsvg2-dev libsoup-3.0-dev libayatana-appindicator3-dev libxdo-dev
# For the .rpm as well:
sudo apt install -y rpm
```

Fedora: `sudo dnf install webkit2gtk4.1-devel gtk3-devel librsvg2-devel libsoup3-devel libappindicator-gtk3-devel xdotool-devel patchelf rpm-build`.

Windows (PowerShell, once):

```powershell
winget install Rustlang.Rustup
winget install OpenJS.NodeJS.LTS
winget install Microsoft.VisualStudio.2022.BuildTools
# Then, in the Visual Studio Installer, tick "Desktop development with C++".
corepack enable
```

## Build

```bash
pnpm install --frozen-lockfile
pnpm tauri build
```

The installers are in `target/release/bundle/`:

| System | Files |
|---|---|
| Windows | `nsis/Universal Transliterator_2.1.0_x64-setup.exe`, `msi/Universal Transliterator_2.1.0_x64_en-US.msi` |
| Linux | `appimage/…_amd64.AppImage`, `deb/…_amd64.deb`, `rpm/…x86_64.rpm` |

Only some of them: `pnpm tauri build --bundles appimage` (or `deb`, `rpm`, `nsis`, `msi`).
The program alone, without installers: `pnpm tauri build --no-bundle` →
`target/release/universal-transliterator(.exe)`.

While developing, `pnpm tauri dev` runs the window with live reloading.

## Tests

```bash
pnpm typecheck                         # TypeScript
pnpm test                              # the window's logic (vitest)
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked        # engines, model store, settings, commands
target/release/universal-transliterator --self-test
```

The self-test checks the rule-based engines, the script converter, the edit-preserving merge,
storage and Word export, and every downloaded engine that is installed (IndicXlit, Pinyin, Mozc).
To test those too: `universal-transliterator --install` first (about 170 MB).

Spelling and grammar from the command line (after `--install spelling grammar`, 176 + 310 MB):

```bash
target/release/universal-transliterator --spell hi "संग्रहलय में विज्ञान"
target/release/universal-transliterator --grammar en "This are a exhibit."
```

## Layout

```text
src/                 the window (Preact + TypeScript): Transliterate, Translate, Setup, dialogs
src-tauri/           the app (Rust): commands, model store and downloads, IndicXlit worker,
                     the conversion pipeline, the translation setup and server, the command line
crates/text          tokenizer, three-way merge, minimal edits
crates/transliteration  languages, ITRANS/IAST and the other rule-based engines, script converter
crates/pinyin        Mandarin: Pinyin to characters over Rime's dictionaries (pure Rust)
crates/kana          Japanese: romaji to kana, kana–kanji over Mozc's dictionary (pure Rust)
crates/keyboards     on-screen keyboard layouts
crates/export        Word (.docx) export
scripts/             the translation server (indictrans2-server.py), the dictionary catalogue
                     generator (gen_spelling.py) and an SBOM generator
```

## Models and data

Nothing large is in the repository or the installers. The app downloads, once, from the addresses
in `src-tauri/src/models.rs` (each with a SHA-256 sum and a second address on Benchtop's
`models-v1` release where there is one):

* ONNX Runtime 1.22.0 (Microsoft's packages on PyPI)
* IndicXlit encoder, decoder and vocabulary (as Universal Transliterator 1.2.0 shipped them)
* Rime `pinyin_simp`, `luna_pinyin` and `essay` dictionaries, compiled on the computer into
  `zh-hans.utdict` and `zh-hant.utdict`
* Mozc's `dictionary00–09.txt`, `connection_single_column.txt` and `id.def`, compiled into
  `ja.utdict`

* 35 Hunspell dictionaries from LibreOffice's repository at one commit
  (`src-tauri/src/catalogue/spelling.rs`, written by `scripts/gen_spelling.py`), cleaned up on the
  computer into `dictionary.aff` / `dictionary.dic`
* LanguageTool 6.8 (`languagetool-standalone-6.8.zip` from Maven Central) and the Eclipse Temurin
  21 JRE for the platform (Adoptium's GitHub releases)

The translation setup (`src-tauri/src/indic.rs`, from Benchtop) downloads uv, a private Python,
PyTorch, Transformers and the Hugging Face models into the translation folder.

To move to a newer LibreOffice commit, check out its dictionaries (see the top of
`scripts/gen_spelling.py`), change `COMMIT` and run
`python3 scripts/gen_spelling.py /tmp/lodict src-tauri/src/catalogue/spelling.rs && cargo fmt`.
