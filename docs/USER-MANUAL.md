# User manual

Universal Transliterator has two views, each with two panes: **Transliterate**
(<kbd>Ctrl</kbd>+<kbd>1</kbd>) turns Roman letters into a script as you type, and **Translate**
(<kbd>Ctrl</kbd>+<kbd>2</kbd>) translates text between languages. **Setup** (in the menu, and on
the first start) downloads the models once. Spelling and grammar are checked in both views.

## Setup: the one-time downloads

The installers contain the app only. Open *Menu → Setup: models and folders*:

**Typing models** go into the *models folder* (choose any folder with *Change…*, for example on
another drive); spelling dictionaries and LanguageTool are kept there too. *Download all* fetches about 170 MB; each item can also be downloaded or
removed on its own:

| Item | For | Download |
|---|---|---|
| ONNX Runtime 1.22 | running IndicXlit | about 16 MB |
| IndicXlit (AI4Bharat) | typing Indian languages by sound | about 48 MB |
| Mandarin, simplified (Rime Pinyin) | 简体 | about 1.3 MB |
| Mandarin, traditional (Rime Luna Pinyin) | 繁體 | about 6.8 MB |
| Japanese (Mozc dictionary) | kana–kanji conversion | about 97 MB |

Every file is checked against its SHA-256 sum, and a second address is tried if the first fails.
The Pinyin and Mozc dictionaries are compiled on your computer after downloading (a few seconds).

*No internet on this computer?* Click *Download elsewhere…*: it lists the files as `wget` lines.
Download them on another computer into one folder, bring the folder over, and click *Import from a
folder…*.

**Translation** goes into the *translation folder* (2–15 GB depending on the models). *Set up
translation on this computer* installs a private Python with PyTorch there (using Python 3.10–3.12
from the computer, or its own copy) and the model you choose first; nothing is installed
system-wide. More models can be added later in the same place:

- **IndicTrans2**: English ⇄ the 22 scheduled languages of India. Indian languages → English needs
  a free Hugging Face access token once (the model asks you to accept its terms); the token is used
  for that download only and is not saved.
- **M2M-100**, **NLLB-200**, **MADLAD-400**: many other languages (see
  [LANGUAGE-SUPPORT.md](LANGUAGE-SUPPORT.md#translation)).
- **Any Hugging Face translation model** by name (`Helsinki-NLP/opus-mt-en-ar`); code that comes
  with a model is never run.

If you already use **Ollama** (or LM Studio, or a llama.cpp server), no download is needed: choose
*Chat model* under Translate.

**Spelling and grammar** (optional):

- *Dictionaries for my languages* downloads the dictionaries of the languages you type and translate
  (and English); *All 35* downloads every one (176 MB), and each language can be downloaded or
  removed on its own (the × on its button).
- *LanguageTool* downloads LanguageTool 6.8 with its own Java runtime (about 310 MB, 560 MB on
  disk). *Stop* frees its memory; it starts again with the next check.

## Transliterate: the two panes

Type in **Roman letters** on the left. The **output** on the right updates as you type.
Both panes are ordinary editors: select, cut, paste and undo (<kbd>Ctrl</kbd>+<kbd>Z</kbd>)
work in each.

The output is yours to edit. If you fix a word on the right and then keep typing on the
left, your fix stays. If you later retype that same word on the left, the new spelling
wins for that word only.

## Choosing a language

Click the language button in the middle of the title bar or press
<kbd>Ctrl</kbd>+<kbd>L</kbd>. Type part of a name in English or in its own script
(`kan`, `ಕನ್ನಡ`, `tam`…) and press <kbd>Enter</kbd>. Recently used languages are at the
top; <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>L</kbd> switches back to the previous one,
handy when you alternate between, say, Hindi and Kannada.

The list shows how each language is converted, or *needs setup* when its download is missing (a
yellow *Set up* button then appears next to the language):

| Shown as | Engine |
|---|---|
| **AI** | AI4Bharat IndicXlit neural model, run on this computer. Natural, forgiving spelling. |
| **Dictionary** | Rime Pinyin dictionaries (Mandarin) or Mozc's dictionary (Japanese). |
| **Rules** | Deterministic rules (Korean, Vietnamese Telex, Arabic, Persian, Hebrew, Greek, Cyrillic, Armenian, Georgian, Ethiopic, Ol Chiki). |
| **Keyboard** | No conversion: type with the on-screen keyboard or your system layout (Thai). |

Next to the language, a switch chooses **AI / Exact** (Indian languages), **简体 / 繁體**
(Mandarin) or **ひらがな・漢字 / カタカナ** (Japanese); <kbd>Ctrl</kbd>+<kbd>M</kbd> flips it.

## Alternatives

Put the cursor on (or just after) a word in either pane, or click it. The bar under the
panes lists other spellings:

- <kbd>Alt</kbd>+<kbd>1</kbd> … <kbd>Alt</kbd>+<kbd>9</kbd> or a click picks one;
- **ITRANS** marks the exact rule-based reading;
- **as typed** keeps the Roman word unchanged (for English words in Indic text).

Picked alternatives are remembered for that word and language. To undo one, pick the
first (default) alternative again; to forget everything, use *Preferences → Forget
them*. Learning can be switched off.

In Hindi, about 70 very common chat words (`main`, `nahi`, `kyun`, `aap`, `kahan`…)
start with their standard spelling (मैं, नहीं, क्यों, आप, कहाँ). The AI model's own
readings are still in the bar if you meant something else.

For Mandarin, alternatives are whole readings of the Pinyin segment and of its first word. For
Japanese, a phrase is converted as one sentence; the alternatives offer other readings of the
whole phrase and of each part.

## Keeping text unchanged

- `{anything}` — the braces disappear and the text inside is kept: `mera {laptop}` →
  `मेरा laptop`. Use `{{` for a literal `{`.
- Links (`https://…`, `www.…`) and e-mail addresses are kept automatically.
- Numbers stay as typed unless *Native digits* is on.

## Exact mode (ITRANS / IAST)

For Indic languages, the **Exact** switch (<kbd>Ctrl</kbd>+<kbd>M</kbd>) replaces the AI
model with deterministic rules. It is case-sensitive:

| Type | Get | Type | Get |
|---|---|---|---|
| `a aa/A i ii/I u uu/U` | अ आ इ ई उ ऊ | `RRi` / `R^i` / `ṛ` | ऋ |
| `e ai o au` | ए ऐ ओ औ | `M` / `.n` | ं (anusvara) |
| `k kh g gh ~N` | क ख ग घ ङ | `H` | ः (visarga) |
| `ch Ch j jh ~n` | च छ ज झ ञ | `.N` / `~` | ँ (chandrabindu) |
| `T Th D Dh N` | ट ठ ड ढ ण | `.h` | ् (explicit virama) |
| `t th d dh n` | त थ द ध न | `.a` / `'` | ऽ (avagraha) |
| `sh Sh s h` | श ष स ह | `OM` | ॐ |
| `kSh` / `x`, `GY` / `j~n` | क्ष, ज्ञ | `q K G z f .D .Dh` | क़ ख़ ग़ ज़ फ़ ड़ ढ़ |

IAST and ISO 15919 letters (`ā ī ū ṛ ṃ ḥ ś ṣ ṭ ḍ ṇ ñ ṅ`) work too. In Sanskrit a word
ending in a consonant gets a virama (`bhaarat` → भारत्); other languages follow Hindi
spelling (`bhaarat` → भारत). `|` and `||` give । and ॥ in every Indic mode.

Tamil, Telugu, Kannada and Malayalam have short and long *e* and *o*: there `e` and `o`
are the short vowels and `E` and `O` the long ones (`koDu` → ಕೊಡು, `kODu` → ಕೋಡು,
`maaDuttEne` → ಮಾಡುತ್ತೇನೆ). Elsewhere `e`/`E` and `o`/`O` are the same vowel.

## Script converter

<kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>K</kbd> (or the ⤨ button on the output) converts the output
between Indian scripts, or romanizes it as IAST, ISO 15919, ITRANS or simple Roman
(`अभिष्ट श्रीवास्तव` → `abhisht shrivastav`). Copy the result or replace the output with it;
<kbd>Ctrl</kbd>+<kbd>Z</kbd> in the output undoes a replacement. It works on translations too.

## On-screen keyboard

<kbd>Ctrl</kbd>+<kbd>K</kbd> shows a keyboard for the language's script, with a row of vowel signs
and marks. Keys go into the pane you used last, so a missing letter can be added to the output
directly.

## Translate

1. Choose **From** (or *Detect from the script*) and **To** in the pane headers.
2. Type or paste text on the left, open a file (<kbd>Ctrl</kbd>+<kbd>O</kbd>, or drop it on the
   window), or click 文A on the output of Transliterate to bring that text over.
3. Press **Translate** (<kbd>Ctrl</kbd>+<kbd>Enter</kbd>). The translation appears piece by
   piece; **Stop** keeps what is done.
4. Edit the translation freely: it is an ordinary editor, with find and replace
   (<kbd>Ctrl</kbd>+<kbd>F</kbd>, <kbd>Ctrl</kbd>+<kbd>H</kbd>), script conversion, copy, save
   (<kbd>Ctrl</kbd>+<kbd>S</kbd>) and Word export (<kbd>Ctrl</kbd>+<kbd>E</kbd>).

Blank lines, indentation, list markers and headings are kept; long lines are translated sentence by
sentence. **SRT and VTT subtitles** keep their numbering and times: only the cue text is translated.
⇄ swaps the languages, and the texts once there is a translation.

**Model** (bottom bar) chooses IndicTrans2, another downloaded model, or a *Chat model*. The
translation server on this computer starts by itself the first time you translate (loading a model
takes up to a minute) and stops when the app closes; ⚙ shows its address and a button to stop it
sooner. For a chat model, ⚙ holds the server address (Ollama's
`http://localhost:11434/v1/chat/completions` by default), the model name (for Ollama, run
`ollama pull gemma3:12b` once), and an optional note on what the text is about, which helps chat
models with names and terms.

Text goes only to a server on this computer. To use a server elsewhere on your network, turn on
*Preferences → Allow a translation server on another computer*.

## Spelling and grammar

Once a language's dictionary is downloaded, words that are not in it get a **wavy red line** a
moment after you stop typing: in the output of Transliterate and in both panes of Translate. With
LanguageTool installed, **blue** lines mark grammar and **yellow dotted** lines mark style, in the
languages it covers (English, German, French, Spanish, Portuguese, Italian, Dutch, Polish, Russian,
Ukrainian, Belarusian, Greek, Arabic, Persian, Tamil, Japanese, Chinese and more).

- Put the cursor in an underlined word (click it, or press <kbd>F8</kbd> for the next one and
  <kbd>Shift</kbd>+<kbd>F8</kbd> for the previous one). The bar under the pane shows what is wrong
  and the suggestions: click one to replace the word (<kbd>Ctrl</kbd>+<kbd>Z</kbd> undoes it).
- **Add to dictionary** keeps the word for that language from now on (also for LanguageTool);
  **Ignore** hides that one mistake until the app is closed.
- <kbd>F7</kbd> checks the pane now, including grammar when *Check grammar as I type* is off or the
  text is long (automatic grammar checks stop at 60,000 characters).
- The word you are typing in the Roman pane is checked once you finish it.
- Words in another script, numbers, links, e-mail addresses and all-capital abbreviations are not
  checked.
- English follows *Preferences → English spelling*: British and Indian (*colour*, *organise*,
  the default) or American (*color*, *organize*).

LanguageTool starts with the first check (the first answer takes a few seconds), uses about 700 MB
of memory while it runs, and stops when the app closes or with *Stop* in Setup. Turn the
underlines or the automatic grammar check off in *Preferences → Spelling and grammar*.

## Files and sessions

- **Save** (<kbd>Ctrl</kbd>+<kbd>S</kbd>) writes the output (or the translation) as UTF-8 text;
  **Save as…** (<kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>S</kbd>) asks for a new name.
- **Export Word document** (<kbd>Ctrl</kbd>+<kbd>E</kbd>) writes a .docx with the script's font
  and the right direction for Arabic-script and Hebrew text.
- **Save Roman input as…** (menu, in Transliterate) keeps your Roman source.
- **Open** (<kbd>Ctrl</kbd>+<kbd>O</kbd>, or drop a file on the window): in Transliterate, plain
  ASCII files are imported into the Roman pane for conversion and anything else opens as the
  output; in Translate, the file becomes the text to translate.
- Both views (text, language, file name) are kept privately and restored on the next start, so
  closing never loses text. Turn this off in Preferences.

Where things are kept:

| | Windows | Linux |
|---|---|---|
| Settings | `%APPDATA%\org.universaltransliterator.UniversalTransliterator\` | `~/.config/universaltransliterator/` |
| Session, remembered alternatives, your dictionary words (`spelling\`) | `%APPDATA%\org.universaltransliterator.UniversalTransliterator\` | `~/.local/share/universaltransliterator/` |
| Models, dictionaries and LanguageTool (default) | `%LOCALAPPDATA%\org.universaltransliterator.UniversalTransliterator\models\` | `~/.local/share/universaltransliterator/models/` |
| Translation (default) | `%LOCALAPPDATA%\org.universaltransliterator.UniversalTransliterator\translation\` | `~/.local/share/universaltransliterator/translation/` |

*About* shows the folders in use; Setup can open them. On Windows, uninstalling keeps them unless
you tick *Delete the application data* in the uninstaller.

## Command line

On Windows the program is `universal-transliterator.exe` in the install folder
(`%LOCALAPPDATA%\Universal Transliterator\` for the `.exe` installer).

```bash
universal-transliterator --to hi "mera naam abhisht hai"
universal-transliterator --to kn < notes.txt > notes-kn.txt
universal-transliterator --to sa --exact "OM namaH shivaaya"
universal-transliterator --to hi --native-digits "2026 mein"
universal-transliterator --to zh --traditional "taiwan de tianqi hen hao"
universal-transliterator --to ja --katakana "konpyu-ta-"
universal-transliterator --list-languages
universal-transliterator --install              # all typing models; or: --install ja zh-hans
universal-transliterator --install spelling     # all 35 dictionaries; or: --install spell-hi spell-ta
universal-transliterator --install grammar      # LanguageTool and its Java
universal-transliterator --spell ta "வணக்கம் நண்பர்"   # misspelled words with suggestions
universal-transliterator --grammar en < notes.txt      # LanguageTool's findings (starts it briefly)
universal-transliterator --import ~/model-files # install from files downloaded elsewhere
universal-transliterator --models               # what is installed, and where
universal-transliterator --self-test            # checks every engine
```

Learned choices are applied on the command line too. A file name as the only argument opens it in
the window.

## Troubleshooting

- **A language says *needs setup*, or the status bar says IndicXlit is not installed**: open Setup
  and download it (or run `universal-transliterator --install`). Until then the app uses the exact
  rules.
- **A download fails**: Setup tries a second address for each file; check the connection (and
  `HTTPS_PROXY` if your network needs a proxy), or use *Download elsewhere* and *Import from a
  folder*.
- **No underlines**: check that the language's dictionary is downloaded (Setup → Spelling and
  grammar) and that *Underline spelling mistakes* is on in Preferences; Japanese, Chinese,
  Malayalam, Urdu, Punjabi and Odia have no dictionary.
- **Grammar is not checked**: LanguageTool needs to be downloaded; if it fails to start, see
  `languagetool/LanguageTool-6.8/server.log` in the models folder.
- **Translate says the server is not answering**: for a chat model, start Ollama (or your server);
  for the models on this computer, see `indictrans2/server.log` in the translation folder.
- **The window is blank on Linux**: start it with `WEBKIT_DISABLE_DMABUF_RENDERER=1` (some
  graphics drivers need it).
- **The AppImage does not start**: run it with `--appimage-extract-and-run`.
