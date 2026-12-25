# Privacy and network use

Universal Transliterator has no account, no telemetry, no update checks and no advertising.

## When it goes online

Only when you ask, in Setup (or with `--install` on the command line):

| What | From |
|---|---|
| ONNX Runtime | `files.pythonhosted.org` (PyPI), or Benchtop's release on `github.com` |
| IndicXlit | `raw.githubusercontent.com` (this project's 1.2.0 sources), or Benchtop's release |
| Pinyin dictionaries | `raw.githubusercontent.com` (rime/rime-pinyin-simp, rime-luna-pinyin, rime-essay) |
| Mozc dictionary | `raw.githubusercontent.com` (google/mozc) |
| Spelling dictionaries | `raw.githubusercontent.com` (LibreOffice/dictionaries, one fixed commit) |
| LanguageTool | `repo1.maven.org`, or `repo.maven.apache.org` (Maven Central: `languagetool-standalone-6.8.zip`) |
| Java for LanguageTool | `github.com` (adoptium/temurin21-binaries releases) |
| Translation setup | `github.com` (uv, Python), `pypi.org` / `files.pythonhosted.org` and `download.pytorch.org` (PyTorch and libraries), `huggingface.co` (models) |

Every typing-model, dictionary, LanguageTool and Java file is checked against a SHA-256 sum written
into the app before it is used.
Downloads use the system's proxy settings and certificate store. The Hugging Face token (for
IndicTrans2's Indian → English model) is used for that download only and is never saved.

## What stays on this computer

* Typing: the conversion engines and models run inside the app (IndicXlit in a second process of
  the same program, talking over its standard input and output). No sockets are opened.
* Spelling: the dictionaries are read inside the app. Words you add are kept in
  `spelling/<dictionary>.txt` in your data folder.
* Grammar: the text goes to the LanguageTool server on `127.0.0.1` that the app starts (it listens
  on this computer only, and is stopped when the app closes). LanguageTool's own online features
  are not used.
* Translation: the text goes to the translation server on `127.0.0.1` that the app starts (it
  listens on this computer only), or to the chat server you set. A server on another computer is
  refused unless you allow it in *Preferences → Translation*.
* Settings, the restored session and the remembered alternatives are files in your profile folder
  (on Linux they are created readable only by you). *Preferences* can turn off the session and the
  learning, and forget what was learned.

## Window security

The window runs with a content security policy that allows only the app's own files and its
commands; it cannot load remote pages or scripts. File dialogs, the clipboard and opening links
go through the app's commands; links open only `http` and `https` addresses in your browser.
