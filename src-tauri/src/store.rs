//! Settings, the working session, learned word choices, and where they live.
//! Every file is written whole to a temporary file next to it and renamed into
//! place; on Linux and macOS the files are private to the user (0600, folders 0700).

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

/// Largest document opened, saved or exported.
pub const MAX_DOCUMENT_BYTES: u64 = 16 * 1024 * 1024;
pub const MAX_LEARNED_ENTRIES: usize = 50_000;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    pub version: u32,
    pub language: String,
    /// Editor font size in points.
    #[serde(alias = "font_size")]
    pub font_size: u16,
    #[serde(alias = "show_keyboard")]
    pub show_keyboard: bool,
    /// "dark", "light" or "system".
    pub theme: String,
    /// Restore both panes on the next start.
    pub autosave: bool,
    /// Remember chosen alternatives across sessions.
    #[serde(alias = "learning_enabled")]
    pub learning_enabled: bool,
    /// "simplified" or "traditional".
    #[serde(alias = "chinese_variant")]
    pub chinese_variant: String,
    /// "hiragana" (kana–kanji conversion) or "katakana".
    #[serde(alias = "japanese_mode")]
    pub japanese_mode: String,
    /// Languages switched to exact (ITRANS / IAST) mode.
    #[serde(alias = "exact_languages")]
    pub exact_languages: Vec<String>,
    /// Most recently used languages, newest first.
    #[serde(alias = "recent_languages")]
    pub recent_languages: Vec<String>,
    /// Write 0–9 with the script's own digits.
    #[serde(alias = "native_digits")]
    pub native_digits: bool,
    /// Stack the panes instead of side by side.
    #[serde(alias = "vertical_layout")]
    pub vertical_layout: bool,
    /// Where the typing models and dictionaries are kept (empty: the default folder).
    pub models_dir: String,
    /// Where the translation setup (Python, PyTorch and models) is kept (empty: the default).
    pub translation_dir: String,
    /// The first-run setup screen has been shown.
    pub setup_seen: bool,
    /// "transliterate" or "translate".
    pub view: String,
    pub translate_from: String,
    pub translate_to: String,
    /// OpenAI-compatible chat address of the translation server.
    pub translate_server: String,
    pub translate_model: String,
    pub translate_context: String,
    /// Allow a translation server on another computer (off: this computer only).
    pub allow_remote_server: bool,
    /// Underline misspelled words (with a downloaded Hunspell dictionary).
    pub spell_check: bool,
    /// Check grammar with LanguageTool after a pause in typing.
    pub grammar_check: bool,
    /// English spelling: "en-GB" (British and Indian) or "en-US".
    pub english_variant: String,
}

pub const DEFAULT_SERVER: &str = "http://localhost:11434/v1/chat/completions";

impl Default for Settings {
    fn default() -> Self {
        Self {
            version: 3,
            language: "hi".into(),
            font_size: 16,
            show_keyboard: false,
            theme: "dark".into(),
            autosave: true,
            learning_enabled: true,
            chinese_variant: "simplified".into(),
            japanese_mode: "hiragana".into(),
            exact_languages: Vec::new(),
            recent_languages: Vec::new(),
            native_digits: false,
            vertical_layout: false,
            models_dir: String::new(),
            translation_dir: String::new(),
            setup_seen: false,
            view: "transliterate".into(),
            translate_from: "en".into(),
            translate_to: "hi".into(),
            translate_server: DEFAULT_SERVER.into(),
            translate_model: "indictrans2".into(),
            translate_context: String::new(),
            allow_remote_server: false,
            spell_check: true,
            grammar_check: false,
            english_variant: "en-GB".into(),
        }
    }
}

impl Settings {
    /// Keeps every value in range after loading or receiving it from the window.
    pub fn sanitize(&mut self) {
        self.font_size = self.font_size.clamp(9, 72);
        if !matches!(self.theme.as_str(), "system" | "light" | "dark") {
            self.theme = "dark".into();
        }
        if !matches!(self.chinese_variant.as_str(), "simplified" | "traditional") {
            self.chinese_variant = "simplified".into();
        }
        if !matches!(self.japanese_mode.as_str(), "hiragana" | "katakana") {
            self.japanese_mode = "hiragana".into();
        }
        if !matches!(self.view.as_str(), "transliterate" | "translate") {
            self.view = "transliterate".into();
        }
        let valid_id = |id: &String| {
            !id.is_empty()
                && id.len() <= 16
                && id.chars().all(|ch| ch.is_ascii_alphanumeric() || ch == '-')
        };
        self.exact_languages.retain(valid_id);
        self.exact_languages.truncate(64);
        self.recent_languages.retain(valid_id);
        self.recent_languages.truncate(8);
        if ut_transliteration::language(&self.language).is_none() {
            self.language = ut_transliteration::DEFAULT_LANGUAGE.into();
        }
        for text in [&mut self.translate_from, &mut self.translate_to] {
            if !valid_id(text) {
                *text = "en".into();
            }
        }
        for text in [
            &mut self.models_dir,
            &mut self.translation_dir,
            &mut self.translate_server,
            &mut self.translate_model,
        ] {
            if text.len() > 4096 {
                text.clear();
            }
        }
        self.translate_context.truncate(2000);
        if !matches!(self.english_variant.as_str(), "en-GB" | "en-US") {
            self.english_variant = "en-GB".into();
        }
        self.version = 3;
    }
}

/// Both panes of both views, restored on the next start.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default, rename_all = "camelCase")]
pub struct Session {
    pub version: u32,
    pub language: String,
    pub exact: bool,
    pub roman: String,
    pub output: String,
    /// The last automatically generated output (the base for merging edits).
    #[serde(alias = "auto_output")]
    pub auto_output: String,
    pub path: Option<PathBuf>,
    pub modified: bool,
    /// Translation view: the source text and the (editable) translation.
    pub source: String,
    pub translation: String,
}

/// Alternatives the person picked, per language namespace and Roman key.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct Learned {
    pub version: u32,
    pub choices: BTreeMap<String, BTreeMap<String, String>>,
}

impl Learned {
    pub fn get(&self, namespace: &str, key: &str) -> Option<&String> {
        self.choices.get(namespace).and_then(|map| map.get(key))
    }

    pub fn set(&mut self, namespace: &str, key: &str, value: &str) {
        if key.chars().count() > 128
            || value.chars().count() > 256
            || self.len() >= MAX_LEARNED_ENTRIES
        {
            return;
        }
        self.choices
            .entry(namespace.to_owned())
            .or_default()
            .insert(key.to_owned(), value.to_owned());
    }

    pub fn remove(&mut self, namespace: &str, key: &str) -> bool {
        let removed = self
            .choices
            .get_mut(namespace)
            .is_some_and(|map| map.remove(key).is_some());
        self.choices.retain(|_, map| !map.is_empty());
        removed
    }

    pub fn len(&self) -> usize {
        self.choices.values().map(BTreeMap::len).sum()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// The app's folders on this computer.
#[derive(Clone, Debug)]
pub struct Paths {
    pub config_dir: PathBuf,
    pub data_dir: PathBuf,
    /// Large, machine-specific data (models; not roamed on Windows).
    pub local_dir: PathBuf,
}

fn app_folder(base: PathBuf) -> PathBuf {
    if cfg!(target_os = "linux") {
        // The folder name 1.x used, so settings and learned words carry over.
        base.join("universaltransliterator")
    } else {
        // The bundle identifier, as Tauri apps use: not the install folder (which the Windows
        // installer names after the product), and removed by the uninstaller only when asked.
        base.join(crate::APP_ID)
    }
}

impl Paths {
    pub fn discover() -> Result<Self, String> {
        let home = || dirs::home_dir().unwrap_or_else(std::env::temp_dir);
        let config_dir = app_folder(dirs::config_dir().unwrap_or_else(|| home().join(".config")));
        let data_dir = app_folder(dirs::data_dir().unwrap_or_else(|| home().join(".local/share")));
        let local_dir =
            app_folder(dirs::data_local_dir().unwrap_or_else(|| home().join(".local/share")));
        let paths = Self {
            config_dir,
            data_dir,
            local_dir,
        };
        for path in [&paths.config_dir, &paths.data_dir, &paths.local_dir] {
            fs::create_dir_all(path)
                .map_err(|error| format!("Cannot create {}: {error}", path.display()))?;
            private_folder(path);
        }
        Ok(paths)
    }

    pub fn settings_file(&self) -> PathBuf {
        self.config_dir.join("settings.json")
    }
    pub fn session_file(&self) -> PathBuf {
        self.data_dir.join("session.json")
    }
    pub fn learned_file(&self) -> PathBuf {
        self.data_dir.join("learned.json")
    }
    pub fn default_models_dir(&self) -> PathBuf {
        self.local_dir.join("models")
    }
    pub fn default_translation_dir(&self) -> PathBuf {
        self.local_dir.join("translation")
    }
    /// Where 1.x kept the session on Linux, read once when there is no newer one.
    pub fn old_session_file(&self) -> Option<PathBuf> {
        let state = std::env::var_os("XDG_STATE_HOME")
            .map(PathBuf::from)
            .or_else(dirs::data_local_dir)
            .map(|base| {
                base.join("universaltransliterator")
                    .join("universal-transliterator")
                    .join("session.json")
            })?;
        cfg!(target_os = "linux").then_some(state)
    }

    pub fn models_dir(&self, settings: &Settings) -> PathBuf {
        if settings.models_dir.trim().is_empty() {
            self.default_models_dir()
        } else {
            PathBuf::from(settings.models_dir.trim())
        }
    }

    pub fn translation_dir(&self, settings: &Settings) -> PathBuf {
        if settings.translation_dir.trim().is_empty() {
            self.default_translation_dir()
        } else {
            PathBuf::from(settings.translation_dir.trim())
        }
    }
}

#[cfg(unix)]
fn private_folder(path: &Path) {
    use std::os::unix::fs::PermissionsExt;
    let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o700));
}

#[cfg(not(unix))]
fn private_folder(_path: &Path) {}

#[cfg(unix)]
fn private_file(file: &File) -> io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    file.set_permissions(fs::Permissions::from_mode(0o600))
}

#[cfg(not(unix))]
fn private_file(_file: &File) -> io::Result<()> {
    Ok(())
}

fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, message.to_string())
}

/// Reads a regular UTF-8 file of at most `MAX_DOCUMENT_BYTES` (no symbolic links).
pub fn read_utf8(path: &Path) -> io::Result<String> {
    let metadata = fs::symlink_metadata(path)?;
    if metadata.file_type().is_symlink() {
        return Err(invalid("symbolic links are not opened"));
    }
    if !metadata.is_file() {
        return Err(invalid("this is not a regular file"));
    }
    if metadata.len() > MAX_DOCUMENT_BYTES {
        return Err(invalid("the file is larger than 16 MB"));
    }
    let mut bytes = Vec::with_capacity(metadata.len() as usize);
    File::open(path)?
        .take(MAX_DOCUMENT_BYTES + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_DOCUMENT_BYTES {
        return Err(invalid("the file is larger than 16 MB"));
    }
    // A byte-order mark is not part of the text.
    let bytes = bytes
        .strip_prefix(b"\xEF\xBB\xBF")
        .map(<[u8]>::to_vec)
        .unwrap_or(bytes);
    String::from_utf8(bytes)
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "the file is not UTF-8 text"))
}

/// Writes `contents` to `path` through a temporary file in the same folder.
pub fn atomic_write(
    path: &Path,
    contents: &[u8],
    overwrite: bool,
    private: bool,
) -> io::Result<()> {
    if contents.len() as u64 > MAX_DOCUMENT_BYTES {
        return Err(invalid("the text is larger than 16 MB"));
    }
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    fs::create_dir_all(parent)?;
    if let Ok(metadata) = path.symlink_metadata() {
        if metadata.file_type().is_symlink() {
            return Err(invalid("refusing to replace a symbolic link"));
        }
        if !overwrite {
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                "the file already exists",
            ));
        }
    }
    let mut temp = tempfile::NamedTempFile::new_in(parent)?;
    if private {
        private_file(temp.as_file())?;
    }
    temp.write_all(contents)?;
    temp.as_file().sync_all()?;
    if overwrite {
        temp.persist(path).map_err(|error| error.error)?;
    } else {
        temp.persist_noclobber(path).map_err(|error| error.error)?;
    }
    Ok(())
}

pub fn load_settings(path: &Path) -> Settings {
    let mut settings = read_utf8(path)
        .ok()
        .and_then(|text| serde_json::from_str::<Settings>(&text).ok())
        .unwrap_or_default();
    settings.sanitize();
    settings
}

pub fn save_settings(path: &Path, settings: &Settings) -> io::Result<()> {
    let bytes = serde_json::to_vec_pretty(settings).map_err(|error| invalid(&error.to_string()))?;
    atomic_write(path, &bytes, true, true)
}

pub fn load_session(path: &Path) -> Option<Session> {
    serde_json::from_str(&read_utf8(path).ok()?).ok()
}

pub fn save_session(path: &Path, session: &Session) -> io::Result<()> {
    let bytes = serde_json::to_vec(session).map_err(|error| invalid(&error.to_string()))?;
    atomic_write(path, &bytes, true, true)
}

pub fn load_learned(path: &Path) -> Learned {
    let mut learned: Learned = read_utf8(path)
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default();
    learned.choices.retain(|namespace, map| {
        map.retain(|key, value| key.chars().count() <= 128 && value.chars().count() <= 256);
        namespace.len() <= 32 && !map.is_empty()
    });
    learned.version = 1;
    learned
}

pub fn save_learned(path: &Path, learned: &Learned) -> io::Result<()> {
    let mut learned = learned.clone();
    learned.version = 1;
    let bytes = serde_json::to_vec_pretty(&learned).map_err(|error| invalid(&error.to_string()))?;
    atomic_write(path, &bytes, true, true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_round_trip_and_sanitize() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        let mut settings = Settings {
            font_size: 500,
            theme: "neon".into(),
            ..Settings::default()
        };
        settings.recent_languages = vec!["hi".into(), "bad id!".into()];
        save_settings(&path, &settings).unwrap();
        let loaded = load_settings(&path);
        assert_eq!(loaded.font_size, 72);
        assert_eq!(loaded.theme, "dark");
        assert_eq!(loaded.recent_languages, ["hi"]);
    }

    #[test]
    fn reads_settings_from_version_one() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        fs::write(
            &path,
            r#"{"version":2,"language":"ta","window_width":1280,"font_size":20}"#,
        )
        .unwrap();
        let loaded = load_settings(&path);
        assert_eq!(loaded.language, "ta");
        assert_eq!(loaded.font_size, 20);
    }

    #[test]
    fn learned_choices() {
        let mut learned = Learned::default();
        learned.set("hi", "hai", "है");
        assert_eq!(learned.get("hi", "hai").map(String::as_str), Some("है"));
        assert!(learned.remove("hi", "hai"));
        assert!(learned.is_empty());
    }

    #[test]
    fn atomic_write_refuses_to_clobber() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.txt");
        atomic_write(&path, b"one", false, false).unwrap();
        assert!(atomic_write(&path, b"two", false, false).is_err());
        atomic_write(&path, b"two", true, false).unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "two");
        fs::write(&path, b"\xEF\xBB\xBFbom").unwrap();
        assert_eq!(read_utf8(&path).unwrap(), "bom");
    }
}
