//! Universal Transliterator 2: the desktop app (Tauri). The window is a web view
//! (`src/`), and everything it asks for goes through the commands in
//! `commands.rs`: conversion (`pipeline.rs`), files, settings, the one-time model
//! downloads (`models.rs`) and the translation setup (`indic.rs`). Nothing
//! reaches the network except the downloads and the translation setup, and only
//! when asked.

pub mod ai;
mod catalogue;
pub mod cli;
mod commands;
pub mod grammar;
pub mod indic;
pub mod models;
pub mod pipeline;
pub mod spell;
pub mod store;

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use tauri::{Emitter, Manager};

use pipeline::{Converter, Neural};
use store::{Paths, Settings};

pub const APP_ID: &str = "org.universaltransliterator.UniversalTransliterator";
pub const REPOSITORY: &str =
    "https://github.com/asrivastava-curatorial-ws/universal-transliterator";

/// Everything the commands share.
pub struct AppState {
    pub paths: Paths,
    pub settings: Mutex<Settings>,
    pub converter: Mutex<Converter>,
    /// Files given on the command line (or by a second launch) for the window to open.
    pub incoming: Mutex<Vec<PathBuf>>,
}

impl AppState {
    pub fn models_dir(&self) -> PathBuf {
        let settings = self.settings.lock().expect("settings");
        self.paths.models_dir(&settings)
    }

    pub fn translation_dir(&self) -> PathBuf {
        let settings = self.settings.lock().expect("settings");
        self.paths.translation_dir(&settings)
    }
}

/// Paths among the arguments that name files to open.
fn files_in(args: &[String]) -> Vec<PathBuf> {
    args.iter()
        .skip(1)
        .filter(|arg| !arg.starts_with('-'))
        .map(PathBuf::from)
        .filter(|path| path.is_file())
        .collect()
}

pub fn run() {
    let paths = match Paths::discover() {
        Ok(paths) => paths,
        Err(error) => {
            eprintln!("universal-transliterator: {error}");
            std::process::exit(1);
        }
    };
    let settings = store::load_settings(&paths.settings_file());
    let learned = if settings.learning_enabled {
        store::load_learned(&paths.learned_file())
    } else {
        store::Learned::default()
    };
    let models_dir = paths.models_dir(&settings);
    let neural = Arc::new(Mutex::new(Neural::default()));
    let incoming = files_in(&std::env::args().collect::<Vec<_>>());

    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, args, _cwd| {
            // A second launch: bring this window forward and open its files here.
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.unminimize();
                let _ = window.set_focus();
            }
            let files = files_in(&args);
            if !files.is_empty() {
                if let Some(state) = app.try_state::<AppState>() {
                    state.incoming.lock().expect("incoming").extend(files);
                }
                let _ = app.emit("ut://incoming", ());
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_window_state::Builder::default().build())
        .setup(move |app| {
            let handle = app.handle().clone();
            let shared = neural.clone();
            let wanted = neural.clone();
            let client = ai::XlitClient::start(
                Arc::new(move |answer| {
                    if let Ok(mut state) = shared.lock() {
                        state.accept(answer);
                    }
                    let _ = handle.emit("ut://xlit", ());
                }),
                Arc::new(move |lang: &str, words: Vec<String>| match wanted.lock() {
                    Ok(mut state) => state.triage(lang, words),
                    Err(_) => words,
                }),
            );
            app.manage(AppState {
                paths,
                settings: Mutex::new(settings),
                converter: Mutex::new(Converter::new(
                    models_dir,
                    learned,
                    Some(client),
                    neural.clone(),
                )),
                incoming: Mutex::new(incoming),
            });
            app.manage(indic::IndicState::default());
            app.manage(spell::Speller::default());
            app.manage(grammar::Grammar::default());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::app_info,
            commands::get_settings,
            commands::set_settings,
            commands::languages,
            commands::keyboard,
            commands::render,
            commands::alternatives,
            commands::choose,
            commands::forget_learned,
            commands::learned_count,
            commands::convert_script,
            commands::script_targets,
            commands::detect_script,
            commands::take_incoming,
            commands::open_document,
            commands::read_document,
            commands::save_document,
            commands::export_docx,
            commands::load_session,
            commands::save_session,
            commands::models_status,
            commands::models_install,
            commands::models_cancel,
            commands::models_remove,
            commands::models_import,
            commands::choose_folder,
            commands::reset_folder,
            commands::open_folder,
            commands::download_commands,
            commands::translate_request,
            commands::open_link,
            commands::proofing_status,
            commands::spell_check,
            commands::spell_suggest,
            commands::spell_add,
            commands::grammar_check,
            commands::grammar_stop,
            indic::indic_status,
            indic::indic_size,
            indic::indic_setup,
            indic::indic_cancel,
            indic::indic_start,
            indic::indic_stop,
            indic::indic_remove,
        ])
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::Destroyed = event {
                if window.label() == "main" {
                    indic::shutdown(window.app_handle());
                    if let Some(grammar) = window.app_handle().try_state::<grammar::Grammar>() {
                        grammar.stop();
                    }
                }
            }
        })
        .run(tauri::generate_context!())
        .unwrap_or_else(|error| {
            eprintln!("universal-transliterator: {error}");
            std::process::exit(1);
        });
}
