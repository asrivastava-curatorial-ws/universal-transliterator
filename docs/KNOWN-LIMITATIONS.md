# Known limitations

## Platform

- Windows 10 / 11 (x64) and Linux (x86-64) are built and released. macOS is not released; the
  code builds there but is untested.
- Windows needs the WebView2 runtime, which Windows 11 and up-to-date Windows 10 include; the
  installer downloads it otherwise.
- The Linux packages are built on Ubuntu 22.04 (glibc 2.35), so they run on that and newer
  distributions. The `.deb` and `.rpm` use the system's WebKitGTK 4.1; the AppImage carries it. If
  the AppImage does not start, run it with `--appimage-extract-and-run`.
- It is an editor, not a system input method. To use the text elsewhere, copy it
  (<kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>C</kbd>), save it, or export it.

## Downloads

- The typing models (about 170 MB) and the translation models (2–15 GB) are downloaded once in
  Setup, from GitHub, PyPI, Hugging Face and the Rime / Mozc repositories. A computer that cannot
  reach them can import the typing models from a folder (*Download elsewhere* lists the files).
  The translation setup has no offline import: set it up on a computer with internet, then copy
  its folder and choose it as the translation folder.
- Chinese and Japanese dictionaries are compiled on the computer after downloading (a few
  seconds each).
- Moving the typing models folder does not move the files: choose the new folder, then download or
  import into it (or copy the old folder's contents there first).

## Conversion quality

- **IndicXlit converts word by word**, without sentence context, and it sometimes reads a short
  word as an English abbreviation (`aap` → एएपी). For Hindi, about 70 of the most common chat
  words (`main`, `nahi`, `kyun`, `aap`, `kahan`…) default to their standard spelling. In the other
  languages, pick the right alternative once and it is remembered for that word.
- The first word in an AI language takes about a second while the model loads. After that, each
  new word takes roughly 50–100 ms on a modest CPU and is cached; the Exact reading shows until the
  AI result arrives.
- **Exact mode** is not available for Urdu, Kashmiri, Sindhi or Manipuri, whose scripts are not
  Brahmic.
- **Japanese** uses Mozc's dictionary and connection costs with a simpler converter than Mozc's
  own (no user history, no suggestions). Homophones such as 来るまで / 車で or 昨日 / 機能 can come out
  the wrong way round: pick the alternative, and it is remembered.
- **Mandarin** chooses words by frequency (Rime's dictionaries) without Rime's full language model.
  Alternatives are whole readings of the segment and its first word.
- **Arabic, Persian and Hebrew** are rule-based. Short vowels are guessed, and the alternatives
  cover the usual other spellings.
- **Thai** has no transliteration. Use the on-screen keyboard or your system Thai layout.

## Translation

- Translation runs on the processor unless an NVIDIA graphics card is chosen in Setup; a page of
  text takes from seconds (IndicTrans2, M2M-100) to minutes (MADLAD-400 on a processor).
- Lines are translated one by one (long lines sentence by sentence), so context across lines is
  limited. Chat models get a short description of the text if you give one.
- NLLB-200 is licensed for non-commercial use only.
- The text is sent only to the translation server on this computer, unless you allow a server on
  another computer in Preferences.

## Editing

- If you edit a word in the output and then change the same word in the Roman pane, the new
  conversion replaces your edit for that word. Edits elsewhere are kept.
- The Roman pane converts up to 1 MB of text; files up to 16 MB can be opened and saved.
- Undo in the output pane covers your own edits; a change made by the conversion (when you type on
  the left) is not undone with Ctrl+Z.
- There is no spell checker for Indian scripts, printing or PDF export. Word export writes one
  paragraph per line with the script's font and right-to-left settings, without other formatting.
