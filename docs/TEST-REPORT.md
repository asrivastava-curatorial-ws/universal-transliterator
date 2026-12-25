# Test report: 2.1.0

Built and tested on Ubuntu 24.04 (x86-64, 2 cores, no GPU) with Rust 1.97.0 and Node 22, on
25 December 2026. GitHub Actions repeats the checks on Ubuntu 22.04 and Windows (`ci.yml`) for
every push. What 2.0.0 was tested for is in its report (in the 2.0.0 sources); this report covers
2.1.0 and what was checked again.

## Automated

| Check | Result |
|---|---|
| `cargo fmt --all -- --check` | clean |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` (Linux) | clean |
| `cargo clippy … -- -D warnings` for Windows (`x86_64-pc-windows-gnu`, std built from source) | clean |
| `cargo test --workspace --locked` | 105 passed: app 41, transliteration 39, text 7, pinyin 7, kana 6, export 3, keyboards 2 |
| `pnpm typecheck` | clean |
| `pnpm test` (vitest) | 38 passed, 16 of them for spelling and grammar (issues following edits, merging, the word being typed, F8 order) |
| `universal-transliterator --self-test` (release, 35 dictionaries installed) | passed in 5.7 s: every dictionary loads, Hindi and English find their mistake |

New Rust tests: dictionary clean-up (affix counts, stray characters, byte-order marks, ISO-8859-7,
numeric flags, Bengali's broken condition), word splitting (other scripts, links, numbers,
abbreviations), UTF-16 offsets, English UK/US choice, LanguageTool language codes and answers, and a
download that drops halfway and must resume with an HTTP range.

## Downloads (real network)

* `--install spelling` in a clean profile: 35 dictionaries (175.8 MB) downloaded, checked against
  their SHA-256 sums, cleaned up and loaded in 57 s. The first run showed two problems, both fixed
  and re-run: a dropped connection failed Belarusian (downloads are now retried and resumed), and
  Bengali's `.aff` has a condition with a missing bracket (now mended).
* `--install grammar`: Java (52 MB) and LanguageTool (258.5 MB) downloaded, checked and unpacked
  (159 MB and 400 MB) in 18 s.
* In the window, *Dictionaries for my languages* (Hindi, Tamil, English UK: 8.7 MB) installed with
  progress on each button, and the underlines appeared without restarting.

## Spelling and grammar from the command line (release build)

* `--spell` with a short sentence in each language (33 runs; `pt` uses the Portugal dictionary):
  planted mistakes were found with suggestions in Hindi (`संग्रहलय` → संग्रहालय among them),
  English, Russian (`музеий` → музей), German (`schoen` → schön), French, Spanish and Bengali
  (`জাদুঘার` → জাদুঘর). Correct sentences gave no findings in 20 languages; a few correct words were
  flagged in Tamil (a vocative form), Kannada (its small list), Hebrew, Nepali and Assamese (see
  [Known limitations](KNOWN-LIMITATIONS.md#spelling-and-grammar)).
* Hindi sentence with suggestions: 0.27 s including loading the dictionary; Sanskrit (16 MB
  dictionary): 0.43 s.
* `--grammar en "This are a exhibit about bees. Their is many bee in the the hive."`: six findings
  (this/are agreement, a/an, their/there, *many bee*, *the the*); 6.9 s including starting Java.
  German (missing comma) and Tamil (பள்ளிக்கு போனேன் → பள்ளிக்குப் போனேன்) also answered; Hindi is
  reported as not covered. No Java process is left afterwards.

## Window (debug build and release AppImage, under Xvfb)

* Transliterate, Hindi: misspelled output words underlined in red a moment after typing stops; the
  word being typed is not underlined until it is finished; F8 from the Roman pane selected the first
  mistake in the output and showed its suggestions; clicking one replaced the word (the pane then
  shows *edited*) and Ctrl+Z brought the old word back; *Add to dictionary* on a name kept it in
  `spelling/spell-hi.txt` and its underline went away.
* Translate, English source: Hunspell and LanguageTool together (2 spelling, 6 grammar); clicking
  *Their* showed LanguageTool's message and *There*; *Add to dictionary* wrote the word to
  `spelling/spell-en-GB.txt`, and after a restart neither checker flagged it.
* Translate, Hindi translation pane: a misspelled word underlined; its suggestion replaced it.
* A profile without dictionaries: the pane's bar says the Hindi dictionary is not downloaded, with
  *Set up…* opening Setup.
* LanguageTool: started with the first check, *Running* in Setup, *Stop* ended the Java process,
  and closing the window with it running left no Java process behind (debug build and AppImage).
* Light and dark themes, the bar's wrapping in a narrow pane, Preferences (spelling, grammar,
  English spelling), the shortcuts list.

## Not tested here

* The Windows installers and the app on Windows: the code is type-checked and linted for Windows
  here, and the GitHub Actions jobs build, test and package it on `windows-latest`. LanguageTool on
  Windows (the Java zip and the server without a console window) is therefore untested.
* macOS (not released).
* Translation with IndicTrans2, M2M-100, NLLB-200 or MADLAD-400 (their downloads are blocked in
  this sandbox); unchanged since 2.0.0.
