//! The commands the window calls.

use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_dialog::DialogExt;

use crate::grammar::{self, Grammar, GrammarIssue, GrammarStatus};
use crate::models::{self, Store};
use crate::pipeline::{Candidate, Options, StatusKind, WordSpan};
use crate::spell::{self, Misspelling, Speller};
use crate::store::{self, Session, Settings};
use crate::AppState;
use ut_transliteration::brahmic::{self, IndicScript, Target};
use ut_transliteration::{language, Engine, Group, LanguageInfo, LANGUAGES};

/// Longest Roman text converted at once (the rest stays as typed).
const MAX_ROMAN_BYTES: usize = 1_000_000;

fn err(error: impl std::fmt::Display) -> String {
    error.to_string()
}

fn language_or_error(id: &str) -> Result<&'static LanguageInfo, String> {
    language(id).ok_or_else(|| format!("Unknown language \"{id}\"."))
}

// --------------------------------------------------------------- app ---

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    version: &'static str,
    platform: &'static str,
    repository: &'static str,
    config_dir: String,
    data_dir: String,
    models_dir: String,
    translation_dir: String,
    default_models_dir: String,
    default_translation_dir: String,
}

#[tauri::command]
pub fn app_info(state: State<'_, AppState>) -> AppInfo {
    let settings = state.settings.lock().expect("settings").clone();
    AppInfo {
        version: env!("CARGO_PKG_VERSION"),
        platform: std::env::consts::OS,
        repository: crate::REPOSITORY,
        config_dir: state.paths.config_dir.display().to_string(),
        data_dir: state.paths.data_dir.display().to_string(),
        models_dir: state.paths.models_dir(&settings).display().to_string(),
        translation_dir: state.paths.translation_dir(&settings).display().to_string(),
        default_models_dir: state.paths.default_models_dir().display().to_string(),
        default_translation_dir: state.paths.default_translation_dir().display().to_string(),
    }
}

#[tauri::command]
pub fn get_settings(state: State<'_, AppState>) -> Settings {
    state.settings.lock().expect("settings").clone()
}

/// Saves settings from the window. A change of models folder points the
/// converter at the new folder; turning learning off forgets nothing on disk.
#[tauri::command]
pub fn set_settings(
    app: AppHandle,
    state: State<'_, AppState>,
    settings: Settings,
) -> Result<Settings, String> {
    let current = state.settings.lock().expect("settings").clone();
    // The folders change only through choose_folder and reset_folder, so a
    // window holding older settings cannot move them back.
    let settings = Settings {
        models_dir: current.models_dir,
        translation_dir: current.translation_dir,
        ..settings
    };
    store_settings(&app, &state, settings)
}

/// Saves settings, pointing the converter and translation server at changed folders.
fn store_settings(
    app: &AppHandle,
    state: &AppState,
    mut settings: Settings,
) -> Result<Settings, String> {
    settings.sanitize();
    let previous = {
        let mut current = state.settings.lock().expect("settings");
        let previous = current.clone();
        *current = settings.clone();
        previous
    };
    if previous.models_dir != settings.models_dir {
        let folder = state.paths.models_dir(&settings);
        state
            .converter
            .lock()
            .expect("converter")
            .set_models_dir(folder);
        models_changed(app);
    }
    if previous.translation_dir != settings.translation_dir {
        crate::indic::shutdown(app);
    }
    store::save_settings(&state.paths.settings_file(), &settings).map_err(err)?;
    Ok(settings)
}

// --------------------------------------------------------- languages ---

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LanguageJs {
    id: &'static str,
    name: &'static str,
    native: &'static str,
    group: &'static str,
    group_label: &'static str,
    keyboard: &'static str,
    /// neural, pinyin, japanese, rules or keyboard.
    engine: &'static str,
    engine_label: &'static str,
    exact_label: &'static str,
    supports_exact: bool,
    rtl: bool,
    example: &'static str,
    note: &'static str,
    exact_note: &'static str,
    font: &'static str,
    native_digits: bool,
    /// Whether a one-time download makes this language better (and which item).
    needs: Vec<&'static str>,
}

fn group_id(group: Group) -> &'static str {
    match group {
        Group::India => "india",
        Group::EastAsia => "east-asia",
        Group::SoutheastAsia => "southeast-asia",
        Group::MiddleEast => "middle-east",
        Group::Europe => "europe",
        Group::Africa => "africa",
    }
}

#[tauri::command]
pub fn languages() -> Vec<LanguageJs> {
    LANGUAGES
        .iter()
        .map(|language| LanguageJs {
            id: language.id,
            name: language.name,
            native: language.native,
            group: group_id(language.group),
            group_label: language.group.label(),
            keyboard: language.keyboard,
            engine: match language.engine {
                Engine::Neural { .. } => "neural",
                Engine::Rime => "pinyin",
                Engine::Kkc => "japanese",
                Engine::Rules => "rules",
                Engine::Keyboard => "keyboard",
            },
            engine_label: language.engine_label(false),
            exact_label: language.engine_label(true),
            supports_exact: language.supports_exact(),
            rtl: language.rtl,
            example: language.example,
            note: language.note,
            exact_note: ut_transliteration::EXACT_NOTE,
            font: language.script.font_family(),
            native_digits: ut_transliteration::has_native_digits(language),
            needs: match language.engine {
                Engine::Neural { .. } => vec!["runtime", "indicxlit"],
                Engine::Rime => vec!["zh-hans", "zh-hant"],
                Engine::Kkc => vec!["ja"],
                _ => Vec::new(),
            },
        })
        .collect()
}

#[tauri::command]
pub fn keyboard(id: String) -> Result<ut_keyboards::Layout, String> {
    let layouts = ut_keyboards::builtins()?;
    ut_keyboards::find(&layouts, &id)
        .cloned()
        .ok_or_else(|| format!("No keyboard \"{id}\"."))
}

// --------------------------------------------------------- conversion ---

/// Offsets of each character in UTF-16 code units (what a text area counts).
fn utf16_offsets(text: &str) -> Vec<usize> {
    let mut offsets = Vec::with_capacity(text.len() + 1);
    let mut at = 0;
    for ch in text.chars() {
        offsets.push(at);
        at += ch.len_utf16();
    }
    offsets.push(at);
    offsets
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RenderRequest {
    language: String,
    roman: String,
    options: Options,
    /// The previous automatic output, and what the output pane holds now.
    base: String,
    ours: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SpanJs {
    /// UTF-16 ranges in the Roman text and in the automatic output.
    roman: [usize; 2],
    output: [usize; 2],
    key: String,
    word: String,
    text: String,
    pending: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Edit {
    /// UTF-16 offsets into `ours`.
    start: usize,
    end: usize,
    text: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    kind: StatusKind,
    text: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RenderResponse {
    auto: String,
    merged: String,
    edit: Option<Edit>,
    words: Vec<SpanJs>,
    pending: usize,
    status: Status,
    truncated: bool,
}

#[tauri::command]
pub async fn render(
    state: State<'_, AppState>,
    request: RenderRequest,
) -> Result<RenderResponse, String> {
    let language = language_or_error(&request.language)?;
    let mut roman = request.roman;
    let truncated = roman.len() > MAX_ROMAN_BYTES;
    if truncated {
        let mut cut = MAX_ROMAN_BYTES;
        while !roman.is_char_boundary(cut) {
            cut -= 1;
        }
        roman.truncate(cut);
    }
    let (rendered, status) = {
        let mut converter = state.converter.lock().expect("converter");
        converter.prepare(language, &request.options);
        let rendered = converter.render(language, &roman, &request.options);
        let status = converter.status(language, &request.options);
        (rendered, status)
    };
    let merged = ut_text::merge3(&request.base, &request.ours, &rendered.text);
    let edit = ut_text::minimal_edit(&request.ours, &merged).map(|(start, end, text)| {
        let offsets = utf16_offsets(&request.ours);
        Edit {
            start: offsets[start],
            end: offsets[end],
            text,
        }
    });
    let roman_offsets = utf16_offsets(&roman);
    let output_offsets = utf16_offsets(&rendered.text);
    let words = rendered
        .words
        .into_iter()
        .map(|span| SpanJs {
            roman: [
                roman_offsets[span.roman.start],
                roman_offsets[span.roman.end],
            ],
            output: [
                output_offsets[span.output.start],
                output_offsets[span.output.end],
            ],
            key: span.key,
            word: span.word,
            text: span.text,
            pending: span.pending,
        })
        .collect();
    Ok(RenderResponse {
        auto: rendered.text,
        merged,
        edit,
        words,
        pending: rendered.pending,
        status: Status {
            kind: status.0,
            text: status.1,
        },
        truncated,
    })
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpanRef {
    key: String,
    word: String,
    text: String,
}

impl SpanRef {
    fn span(self) -> WordSpan {
        WordSpan {
            roman: 0..0,
            output: 0..0,
            key: self.key,
            word: self.word,
            text: self.text,
            pending: false,
        }
    }
}

#[tauri::command]
pub async fn alternatives(
    state: State<'_, AppState>,
    language: String,
    options: Options,
    span: SpanRef,
) -> Result<Option<Vec<Candidate>>, String> {
    let language = language_or_error(&language)?;
    let mut converter = state.converter.lock().expect("converter");
    Ok(converter.alternatives(language, &options, &span.span()))
}

#[tauri::command]
pub async fn choose(
    state: State<'_, AppState>,
    language: String,
    options: Options,
    span: SpanRef,
    text: String,
) -> Result<(), String> {
    let language = language_or_error(&language)?;
    let learned = {
        let mut converter = state.converter.lock().expect("converter");
        converter.choose(language, &options, &span.span(), &text);
        converter.learned.clone()
    };
    if state.settings.lock().expect("settings").learning_enabled {
        store::save_learned(&state.paths.learned_file(), &learned).map_err(err)?;
    }
    Ok(())
}

#[tauri::command]
pub fn forget_learned(state: State<'_, AppState>) -> Result<(), String> {
    state.converter.lock().expect("converter").learned = Default::default();
    let path = state.paths.learned_file();
    if path.exists() {
        std::fs::remove_file(path).map_err(err)?;
    }
    Ok(())
}

#[tauri::command]
pub fn learned_count(state: State<'_, AppState>) -> usize {
    state.converter.lock().expect("converter").learned.len()
}

// ----------------------------------------------------- script converter ---

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TargetJs {
    id: String,
    name: &'static str,
    roman: bool,
}

fn target_id(target: Target) -> String {
    match target {
        Target::Script(script) => format!("script:{}", script.name()),
        Target::Roman(scheme) => format!("roman:{}", scheme.name()),
    }
}

#[tauri::command]
pub fn script_targets() -> Vec<TargetJs> {
    Target::all()
        .into_iter()
        .map(|target| TargetJs {
            id: target_id(target),
            name: target.name(),
            roman: matches!(target, Target::Roman(_)),
        })
        .collect()
}

#[tauri::command]
pub fn convert_script(text: String, target: String) -> Result<String, String> {
    let target = Target::all()
        .into_iter()
        .find(|candidate| target_id(*candidate) == target)
        .ok_or("Unknown script.")?;
    if text.len() > MAX_ROMAN_BYTES {
        return Err("The text is too long to convert at once.".into());
    }
    Ok(brahmic::convert(&text, target))
}

#[tauri::command]
pub fn detect_script(text: String) -> Option<&'static str> {
    brahmic::detect(&text).map(IndicScript::name)
}

// --------------------------------------------------------------- files ---

#[tauri::command]
pub fn take_incoming(state: State<'_, AppState>) -> Vec<String> {
    std::mem::take(&mut *state.incoming.lock().expect("incoming"))
        .into_iter()
        .map(|path| path.display().to_string())
        .collect()
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Document {
    path: String,
    name: String,
    text: String,
    /// Plain ASCII with letters: Roman text to convert rather than output to edit.
    roman: bool,
}

fn read_document_at(path: &Path) -> Result<Document, String> {
    let text = store::read_utf8(path)
        .map_err(|error| format!("Cannot open {}: {error}", path.display()))?;
    let roman = text.is_ascii() && text.chars().any(|ch| ch.is_ascii_alphabetic());
    Ok(Document {
        path: path.display().to_string(),
        name: path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default(),
        text,
        roman,
    })
}

const TEXT_FILTER: &[&str] = &[
    "txt", "text", "md", "srt", "vtt", "csv", "tsv", "html", "xml", "json",
];

#[tauri::command]
pub async fn open_document(app: AppHandle) -> Result<Option<Document>, String> {
    let picked = app
        .dialog()
        .file()
        .add_filter("Text", TEXT_FILTER)
        .add_filter("All files", &["*"])
        .blocking_pick_file();
    let Some(path) = picked.and_then(|file| file.into_path().ok()) else {
        return Ok(None);
    };
    read_document_at(&path).map(Some)
}

#[tauri::command]
pub async fn read_document(path: String) -> Result<Document, String> {
    read_document_at(Path::new(&path))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveRequest {
    text: String,
    /// The file to write; asked for when empty.
    path: Option<String>,
    suggested: Option<String>,
}

#[tauri::command]
pub async fn save_document(app: AppHandle, request: SaveRequest) -> Result<Option<String>, String> {
    let path = match request.path.filter(|path| !path.is_empty()) {
        Some(path) => PathBuf::from(path),
        None => {
            let picked = app
                .dialog()
                .file()
                .set_file_name(request.suggested.as_deref().unwrap_or("text.txt"))
                .add_filter("Text", TEXT_FILTER)
                .blocking_save_file();
            match picked.and_then(|file| file.into_path().ok()) {
                Some(path) => path,
                None => return Ok(None),
            }
        }
    };
    // The save dialog already asked before replacing a file.
    store::atomic_write(&path, request.text.as_bytes(), true, false)
        .map_err(|error| format!("Cannot save {}: {error}", path.display()))?;
    Ok(Some(path.display().to_string()))
}

/// Exports text as a Word document. `rtl` sets right-to-left paragraphs and
/// `font` the font for complex scripts (the output's own font family).
#[tauri::command]
pub async fn export_docx(
    app: AppHandle,
    text: String,
    rtl: bool,
    font: Option<String>,
    suggested: Option<String>,
) -> Result<Option<String>, String> {
    let picked = app
        .dialog()
        .file()
        .set_file_name(suggested.as_deref().unwrap_or("text.docx"))
        .add_filter("Word document", &["docx"])
        .blocking_save_file();
    let Some(mut path) = picked.and_then(|file| file.into_path().ok()) else {
        return Ok(None);
    };
    if path.extension().is_none() {
        path.set_extension("docx");
    }
    let font = font.filter(|font| !font.trim().is_empty() && font.len() <= 64);
    let style = ut_export::DocxStyle {
        rtl,
        complex_font: font,
    };
    ut_export::write_docx_styled(&path, &text, true, &style)
        .map_err(|error| format!("Cannot export {}: {error}", path.display()))?;
    Ok(Some(path.display().to_string()))
}

// ------------------------------------------------------------- session ---

#[tauri::command]
pub fn load_session(state: State<'_, AppState>) -> Option<Session> {
    if !state.settings.lock().expect("settings").autosave {
        return None;
    }
    let path = state.paths.session_file();
    store::load_session(&path).or_else(|| {
        state
            .paths
            .old_session_file()
            .and_then(|old| store::load_session(&old))
    })
}

#[tauri::command]
pub fn save_session(state: State<'_, AppState>, session: Session) -> Result<(), String> {
    let path = state.paths.session_file();
    if !state.settings.lock().expect("settings").autosave {
        // Turning the option off removes what was kept.
        let _ = std::fs::remove_file(path);
        return Ok(());
    }
    store::save_session(&path, &session).map_err(err)
}

// -------------------------------------------------------------- models ---

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelsStatus {
    folder: String,
    default_folder: String,
    translation_folder: String,
    default_translation_folder: String,
    items: Vec<models::ItemStatus>,
    free_space: Option<u64>,
}

#[tauri::command]
pub fn models_status(state: State<'_, AppState>) -> ModelsStatus {
    let settings = state.settings.lock().expect("settings").clone();
    let folder = state.paths.models_dir(&settings);
    ModelsStatus {
        folder: folder.display().to_string(),
        default_folder: state.paths.default_models_dir().display().to_string(),
        translation_folder: state.paths.translation_dir(&settings).display().to_string(),
        default_translation_folder: state.paths.default_translation_dir().display().to_string(),
        items: Store::new(folder.clone()).status(),
        free_space: None,
    }
}

#[tauri::command]
pub async fn models_install(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
) -> Result<(), String> {
    let item = models::find(&id).ok_or_else(|| format!("Unknown item \"{id}\"."))?;
    let folder = state.models_dir();
    std::fs::create_dir_all(&folder)
        .map_err(|error| format!("Cannot create {}: {error}", folder.display()))?;
    let client = models::download_client()?;
    let handle = app.clone();
    let report = move |progress: models::Progress| {
        let _ = handle.emit("ut://models", progress);
    };
    let store = install_store(&app, folder.clone());
    let result = store.install(item, &client, &report).await;
    state.converter.lock().expect("converter").reload();
    models_changed(&app);
    result
}

/// Spelling dictionaries load again, and LanguageTool restarts on its next check.
fn models_changed(app: &AppHandle) {
    if let Some(speller) = app.try_state::<Speller>() {
        speller.reload();
    }
    if let Some(grammar) = app.try_state::<Grammar>() {
        grammar.stop();
    }
}

/// One store per folder for the app's lifetime, so cancelling reaches a running install.
fn install_store(app: &AppHandle, folder: PathBuf) -> std::sync::Arc<Store> {
    use std::collections::HashMap;
    use std::sync::{Arc, Mutex, OnceLock};
    static STORES: OnceLock<Mutex<HashMap<PathBuf, Arc<Store>>>> = OnceLock::new();
    let _ = app;
    STORES
        .get_or_init(|| Mutex::new(HashMap::new()))
        .lock()
        .expect("stores")
        .entry(folder.clone())
        .or_insert_with(|| Arc::new(Store::new(folder)))
        .clone()
}

#[tauri::command]
pub fn models_cancel(app: AppHandle, state: State<'_, AppState>, id: String) {
    install_store(&app, state.models_dir()).cancel(&id);
}

#[tauri::command]
pub fn models_remove(app: AppHandle, state: State<'_, AppState>, id: String) -> Result<(), String> {
    let item = models::find(&id).ok_or_else(|| format!("Unknown item \"{id}\"."))?;
    // The grammar server must let go of its files first (Windows cannot remove files in use).
    models_changed(&app);
    Store::new(state.models_dir()).remove(item).map_err(err)?;
    state.converter.lock().expect("converter").reload();
    Ok(())
}

#[derive(Serialize)]
pub struct ImportResult {
    imported: Vec<String>,
    rejected: Vec<String>,
}

#[tauri::command]
pub async fn models_import(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Option<ImportResult>, String> {
    let Some(folder) = app
        .dialog()
        .file()
        .blocking_pick_folder()
        .and_then(|picked| picked.into_path().ok())
    else {
        return Ok(None);
    };
    let root = state.models_dir();
    let handle = app.clone();
    let (imported, rejected) = tauri::async_runtime::spawn_blocking(move || {
        let report = |progress: models::Progress| {
            let _ = handle.emit("ut://models", progress);
        };
        Store::new(root).import_folder(&folder, &report)
    })
    .await
    .map_err(err)?;
    state.converter.lock().expect("converter").reload();
    models_changed(&app);
    Ok(Some(ImportResult { imported, rejected }))
}

/// Asks for a folder for the typing models ("models") or the translation setup
/// ("translation") and saves it in the settings.
#[tauri::command]
pub async fn choose_folder(
    app: AppHandle,
    state: State<'_, AppState>,
    kind: String,
) -> Result<Option<String>, String> {
    let Some(folder) = app
        .dialog()
        .file()
        .blocking_pick_folder()
        .and_then(|picked| picked.into_path().ok())
    else {
        return Ok(None);
    };
    std::fs::create_dir_all(&folder)
        .map_err(|error| format!("Cannot use {}: {error}", folder.display()))?;
    // Writable? A test file says so before anything is downloaded there.
    let probe = folder.join(".ut-write-test");
    std::fs::write(&probe, b"ok")
        .map_err(|error| format!("Cannot write in {}: {error}", folder.display()))?;
    let _ = std::fs::remove_file(probe);
    let mut settings = state.settings.lock().expect("settings").clone();
    let text = folder.display().to_string();
    match kind.as_str() {
        "models" => settings.models_dir = text.clone(),
        "translation" => settings.translation_dir = text.clone(),
        _ => return Err("Unknown folder.".into()),
    }
    store_settings(&app, &state, settings)?;
    Ok(Some(text))
}

#[tauri::command]
pub fn reset_folder(
    app: AppHandle,
    state: State<'_, AppState>,
    kind: String,
) -> Result<String, String> {
    let mut settings = state.settings.lock().expect("settings").clone();
    match kind.as_str() {
        "models" => settings.models_dir.clear(),
        "translation" => settings.translation_dir.clear(),
        _ => return Err("Unknown folder.".into()),
    }
    let settings = store_settings(&app, &state, settings)?;
    Ok(match kind.as_str() {
        "models" => state.paths.models_dir(&settings),
        _ => state.paths.translation_dir(&settings),
    }
    .display()
    .to_string())
}

fn reveal(path: &Path) -> Result<(), String> {
    std::fs::create_dir_all(path).map_err(err)?;
    let program = if cfg!(target_os = "windows") {
        "explorer"
    } else if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    std::process::Command::new(program)
        .arg(path)
        .spawn()
        .map(|_| ())
        .map_err(|error| format!("Cannot open the folder: {error}"))
}

#[tauri::command]
pub fn open_folder(state: State<'_, AppState>, kind: String) -> Result<(), String> {
    let path = match kind.as_str() {
        "models" => state.models_dir(),
        "translation" => state.translation_dir(),
        "data" => state.paths.data_dir.clone(),
        _ => return Err("Unknown folder.".into()),
    };
    reveal(&path)
}

#[tauri::command]
pub fn download_commands() -> String {
    models::download_commands()
}

#[tauri::command]
pub fn open_link(url: String) -> Result<(), String> {
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        return Err("Only web links can be opened.".into());
    }
    let (program, args): (&str, Vec<&str>) = if cfg!(target_os = "windows") {
        ("rundll32", vec!["url.dll,FileProtocolHandler", &url])
    } else if cfg!(target_os = "macos") {
        ("open", vec![&url])
    } else {
        ("xdg-open", vec![&url])
    };
    std::process::Command::new(program)
        .args(args)
        .spawn()
        .map(|_| ())
        .map_err(|error| format!("Cannot open the link: {error}"))
}

// ---------------------------------------------------- spelling, grammar ---

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SpellingLanguage {
    /// The app's language code (as typed or translated).
    language: String,
    id: String,
    name: &'static str,
    installed: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProofingStatus {
    spelling: Vec<SpellingLanguage>,
    grammar: GrammarStatus,
}

/// Which languages can be spell-checked and grammar-checked here.
#[tauri::command]
pub fn proofing_status(state: State<'_, AppState>, grammar: State<'_, Grammar>) -> ProofingStatus {
    let models = state.models_dir();
    let english = state
        .settings
        .lock()
        .expect("settings")
        .english_variant
        .clone();
    let store = Store::new(models.clone());
    let installed = |id: &str| models::find(id).is_some_and(|item| store.is_installed(item));
    let mut codes: Vec<String> = LANGUAGES.iter().map(|l| l.id.to_string()).collect();
    // Languages that are only translated (not typed).
    for extra in [
        "en", "de", "fr", "es", "pt", "it", "nl", "pl", "tr", "id", "sw",
    ] {
        if !codes.iter().any(|code| code == extra) {
            codes.push(extra.into());
        }
    }
    let spelling = codes
        .into_iter()
        .filter_map(|language| {
            let id = spell::dictionary_for(&language, &english, &installed)?;
            let item = models::find(&id)?;
            Some(SpellingLanguage {
                installed: installed(&id),
                language,
                id,
                name: item.name,
            })
        })
        .collect();
    ProofingStatus {
        spelling,
        grammar: grammar.status(&models),
    }
}

fn spelling_id(state: &AppState, language: &str) -> Option<String> {
    let models = state.models_dir();
    let english = state
        .settings
        .lock()
        .expect("settings")
        .english_variant
        .clone();
    let store = Store::new(models);
    let installed = |id: &str| models::find(id).is_some_and(|item| store.is_installed(item));
    spell::dictionary_for(language, &english, &installed).filter(|id| installed(id))
}

/// The misspelled words of `text` (None when no dictionary for the language is installed).
#[tauri::command]
pub async fn spell_check(
    app: AppHandle,
    state: State<'_, AppState>,
    language: String,
    text: String,
) -> Result<Option<Vec<Misspelling>>, String> {
    let Some(id) = spelling_id(&state, &language) else {
        return Ok(None);
    };
    let models = state.models_dir();
    let data = state.paths.data_dir.clone();
    tauri::async_runtime::spawn_blocking(move || {
        app.state::<Speller>()
            .check(&models, &data, &id, &text)
            .map(Some)
    })
    .await
    .map_err(err)?
}

#[tauri::command]
pub async fn spell_suggest(
    app: AppHandle,
    state: State<'_, AppState>,
    language: String,
    word: String,
) -> Result<Vec<String>, String> {
    let Some(id) = spelling_id(&state, &language) else {
        return Ok(Vec::new());
    };
    let models = state.models_dir();
    tauri::async_runtime::spawn_blocking(move || {
        app.state::<Speller>().suggest(&models, &id, &word)
    })
    .await
    .map_err(err)?
}

/// Adds a word to your own dictionary for the language.
#[tauri::command]
pub fn spell_add(
    state: State<'_, AppState>,
    speller: State<'_, Speller>,
    language: String,
    word: String,
) -> Result<(), String> {
    let id =
        spelling_id(&state, &language).ok_or("No dictionary for this language is installed.")?;
    speller.add(&state.paths.data_dir, &id, &word)
}

/// Grammar issues found by LanguageTool (None when it does not check the language,
/// or is not installed).
#[tauri::command]
pub async fn grammar_check(
    state: State<'_, AppState>,
    grammar: State<'_, Grammar>,
    speller: State<'_, Speller>,
    language: String,
    text: String,
) -> Result<Option<Vec<GrammarIssue>>, String> {
    let english = state
        .settings
        .lock()
        .expect("settings")
        .english_variant
        .clone();
    let Some(code) = grammar::lt_language(&language, &english) else {
        return Ok(None);
    };
    let models = state.models_dir();
    if grammar::installed(&models).is_none() {
        return Ok(None);
    }
    let mut issues = grammar.check(&models, code, &text).await?;
    // Words you added to your dictionary are not LanguageTool's spelling mistakes either.
    if let Some(id) = spelling_id(&state, &language) {
        let personal = speller.personal_words(&state.paths.data_dir, &id);
        if !personal.is_empty() {
            let units: Vec<u16> = text.encode_utf16().collect();
            issues.retain(|issue| {
                !issue.spelling
                    || units
                        .get(issue.start..issue.end)
                        .is_none_or(|word| !personal.contains(&String::from_utf16_lossy(word)))
            });
        }
    }
    Ok(Some(issues))
}

#[tauri::command]
pub fn grammar_stop(grammar: State<'_, Grammar>) {
    grammar.stop();
}

// ---------------------------------------------------------- translation ---

fn is_loopback(url: &str) -> bool {
    let Some(rest) = url
        .strip_prefix("http://")
        .or_else(|| url.strip_prefix("https://"))
    else {
        return false;
    };
    let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
    let host = if let Some(inner) = host.strip_prefix('[') {
        inner.split(']').next().unwrap_or_default()
    } else {
        host.rsplit_once(':').map(|(name, _)| name).unwrap_or(host)
    };
    matches!(host, "localhost" | "127.0.0.1" | "::1") || host.starts_with("127.")
}

/// Sends one chat request to the translation server and returns its reply.
/// Only this computer is allowed unless the settings say otherwise.
#[tauri::command]
pub async fn translate_request(
    state: State<'_, AppState>,
    url: String,
    body: String,
) -> Result<String, String> {
    if !(url.starts_with("http://") || url.starts_with("https://")) {
        return Err("The server address must start with http:// or https://.".into());
    }
    let remote_allowed = state.settings.lock().expect("settings").allow_remote_server;
    if !is_loopback(&url) && !remote_allowed {
        return Err("The translation server is not on this computer. Allow other computers in Preferences first.".into());
    }
    if body.len() > 8_000_000 {
        return Err("The text is too long to send at once.".into());
    }
    models::install_crypto();
    let client = reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(900))
        .no_proxy()
        .build()
        .map_err(err)?;
    let response = client
        .post(&url)
        .header("content-type", "application/json")
        .body(body)
        .send()
        .await
        .map_err(|error| {
            if error.is_connect() {
                "The translation server is not answering. Start it in Setup → Translation, or start Ollama.".to_string()
            } else {
                format!("The translation server could not be reached: {error}")
            }
        })?;
    let status = response.status();
    let text = response.text().await.map_err(err)?;
    if !status.is_success() {
        let detail: String = text.chars().take(400).collect();
        return Err(format!(
            "The translation server answered {status}: {detail}"
        ));
    }
    Ok(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn utf16_offsets_count_surrogates() {
        assert_eq!(utf16_offsets("a😀b"), vec![0, 1, 3, 4]);
        assert_eq!(utf16_offsets("नम"), vec![0, 1, 2]);
    }

    #[test]
    fn loopback_addresses() {
        assert!(is_loopback("http://localhost:11434/v1/chat/completions"));
        assert!(is_loopback("http://127.0.0.1:8800/v1/chat/completions"));
        assert!(is_loopback("http://[::1]:8800/x"));
        assert!(!is_loopback("http://192.168.1.4:8800/x"));
        assert!(!is_loopback("http://localhost.example.com/x"));
        assert!(!is_loopback("file:///etc/passwd"));
    }

    #[test]
    fn every_language_is_described() {
        let list = languages();
        assert_eq!(list.len(), LANGUAGES.len());
        assert!(list.iter().all(|language| !language.font.is_empty()));
    }
}
