//! The command line: `--to`, `--list-languages`, `--diagnostics`, `--self-test`,
//! `--version` and `--help`. Everything else opens the window.

use std::io::{Read, Write};
use std::sync::{Arc, Mutex};

use crate::models::{self, Store};
use crate::pipeline::{Converter, Neural, Options};
use crate::store::{self, Learned, Paths};
use ut_transliteration::brahmic::{self, IndicScript, Romanization, Target};
use ut_transliteration::{language, Engine, LANGUAGES};

const USAGE: &str = "Universal Transliterator: offline transliteration and translation

Usage:
  universal-transliterator [FILE…]               open the window (and the files)
  universal-transliterator --to LANG [TEXT…]     convert TEXT (or standard input)
        --exact            ITRANS / IAST rules for Indian languages
        --traditional      traditional Chinese characters
        --katakana         Japanese in katakana
        --native-digits    the script's own digits
  universal-transliterator --list-languages      language codes
  universal-transliterator --models              what is installed, and where
  universal-transliterator --install [WHAT…]     download: typing (the default), spelling,
                                                 grammar, all, or item ids from --models
  universal-transliterator --import FOLDER       install from files downloaded elsewhere
  universal-transliterator --spell LANG [TEXT…]  misspelled words, with suggestions
  universal-transliterator --grammar LANG [TEXT…] LanguageTool's findings (starts it briefly)
  universal-transliterator --self-test           check every engine on this computer
  universal-transliterator --version

Models and dictionaries are downloaded once, in the window's Setup (or with --install).";

const COMMANDS: &[&str] = &[
    "--to",
    "-t",
    "--list-languages",
    "--models",
    "--install",
    "--import",
    "--spell",
    "--grammar",
    "--diagnostics",
    "--self-test",
    "--version",
    "-V",
    "--help",
    "-h",
];

/// Whether these process arguments ask for the command line rather than the window.
pub fn wanted(args: &[String]) -> bool {
    args.get(1)
        .is_some_and(|first| COMMANDS.contains(&first.as_str()))
}

/// A windowed Windows program has no console; borrow the one it was started from.
#[cfg(windows)]
fn attach_console() {
    #[link(name = "kernel32")]
    extern "system" {
        fn AttachConsole(process_id: u32) -> i32;
    }
    const ATTACH_PARENT_PROCESS: u32 = u32::MAX;
    // SAFETY: AttachConsole has no preconditions; failure (no parent console) is harmless.
    unsafe {
        AttachConsole(ATTACH_PARENT_PROCESS);
    }
}

#[cfg(not(windows))]
fn attach_console() {}

/// Writes to standard output, stopping quietly when the reader goes away (`… | head`).
fn out(text: &str) {
    let stdout = std::io::stdout();
    let mut lock = stdout.lock();
    if lock
        .write_all(text.as_bytes())
        .and_then(|()| lock.flush())
        .is_err()
    {
        std::process::exit(0);
    }
}

/// Runs a command and returns the process exit code.
pub fn main(args: Vec<String>) -> i32 {
    attach_console();
    let command = args.get(1).cloned().unwrap_or_default();
    let rest = args.get(2..).unwrap_or_default().to_vec();
    match command.as_str() {
        "--help" | "-h" => {
            out(&format!("{USAGE}\n"));
            0
        }
        "--version" | "-V" => {
            out(&format!(
                "Universal Transliterator {}\n",
                env!("CARGO_PKG_VERSION")
            ));
            0
        }
        "--list-languages" => {
            list_languages();
            0
        }
        "--models" | "--diagnostics" => {
            diagnostics();
            0
        }
        "--self-test" => self_test(),
        "--install" => install(&rest),
        "--import" => import(&rest),
        "--spell" => spell(&rest),
        "--grammar" => grammar(&rest),
        "--to" | "-t" => convert(&args[1..]),
        _ => {
            eprintln!(
                "universal-transliterator: unknown command \"{command}\" ({} more); try --help",
                rest.len()
            );
            2
        }
    }
}

fn paths_and_settings() -> Option<(Paths, store::Settings)> {
    let paths = Paths::discover().ok()?;
    let settings = store::load_settings(&paths.settings_file());
    Some((paths, settings))
}

fn list_languages() {
    let mut text = String::new();
    for language in LANGUAGES {
        let engine = match language.engine {
            Engine::Neural { .. } if language.supports_exact() => "AI + exact",
            Engine::Neural { .. } => "AI",
            Engine::Rime => "Pinyin dict.",
            Engine::Kkc => "Mozc dict.",
            Engine::Rules => "rules",
            Engine::Keyboard => "keyboard",
        };
        text.push_str(&format!(
            "{:<5} {:<28} {:<14} {}\n",
            language.id, language.name, engine, language.native
        ));
    }
    out(&text);
}

fn diagnostics() {
    let mut text = format!(
        "Universal Transliterator {}\ntarget: {}-{}\nlanguages: {}\n",
        env!("CARGO_PKG_VERSION"),
        std::env::consts::ARCH,
        std::env::consts::OS,
        LANGUAGES.len()
    );
    if let Some((paths, settings)) = paths_and_settings() {
        let folder = paths.models_dir(&settings);
        text.push_str(&format!("settings: {}\n", paths.settings_file().display()));
        text.push_str(&format!("models folder: {}\n", folder.display()));
        let statuses = Store::new(folder).status();
        let width = statuses.iter().map(|s| s.item.id.len()).max().unwrap_or(10);
        for status in statuses {
            text.push_str(&format!(
                "  {:<width$} {}  {}\n",
                status.item.id,
                if status.installed {
                    "installed    "
                } else {
                    "not installed"
                },
                status.item.name
            ));
        }
        text.push_str(&format!(
            "translation folder: {}\n",
            paths.translation_dir(&settings).display()
        ));
    }
    out(&text);
}

/// LANG and the text (the rest of the arguments, or standard input).
fn language_and_text(args: &[String]) -> Option<(String, String)> {
    let language = args.first()?.clone();
    let text = if args.len() > 1 {
        args[1..].join(" ")
    } else {
        let mut input = String::new();
        std::io::stdin()
            .take(16 * 1024 * 1024)
            .read_to_string(&mut input)
            .ok()?;
        input
    };
    Some((language, text))
}

/// `--spell LANG [TEXT…]`: one misspelled word per line, with suggestions.
fn spell(args: &[String]) -> i32 {
    let Some((language, text)) = language_and_text(args) else {
        eprintln!("Usage: --spell LANG [TEXT…] (or the text on standard input)");
        return 2;
    };
    let Some((paths, settings)) = paths_and_settings() else {
        eprintln!("No profile folder.");
        return 1;
    };
    let models = paths.models_dir(&settings);
    let store = Store::new(models.clone());
    let installed = |id: &str| models::find(id).is_some_and(|item| store.is_installed(item));
    let Some(id) = crate::spell::dictionary_for(&language, &settings.english_variant, &installed)
    else {
        eprintln!("There is no spelling dictionary for \"{language}\".");
        return 2;
    };
    if !installed(&id) {
        eprintln!("The dictionary is not installed: universal-transliterator --install {id}");
        return 1;
    }
    let speller = crate::spell::Speller::default();
    match speller.check(&models, &paths.data_dir, &id, &text) {
        Ok(found) => {
            let mut lines = String::new();
            for misspelling in &found {
                let suggestions = speller
                    .suggest(&models, &id, &misspelling.word)
                    .unwrap_or_default();
                lines.push_str(&format!(
                    "{}\t{}\n",
                    misspelling.word,
                    suggestions.join(", ")
                ));
            }
            out(&lines);
            i32::from(!found.is_empty())
        }
        Err(error) => {
            eprintln!("{error}");
            1
        }
    }
}

/// `--grammar LANG [TEXT…]`: LanguageTool's findings, one per line.
fn grammar(args: &[String]) -> i32 {
    let Some((language, text)) = language_and_text(args) else {
        eprintln!("Usage: --grammar LANG [TEXT…] (or the text on standard input)");
        return 2;
    };
    let Some((paths, settings)) = paths_and_settings() else {
        eprintln!("No profile folder.");
        return 1;
    };
    let Some(code) = crate::grammar::lt_language(&language, &settings.english_variant) else {
        eprintln!("LanguageTool does not check \"{language}\".");
        return 2;
    };
    let models = paths.models_dir(&settings);
    if crate::grammar::installed(&models).is_none() {
        eprintln!("LanguageTool is not installed: universal-transliterator --install grammar");
        return 1;
    }
    let grammar = crate::grammar::Grammar::default();
    eprintln!("Starting LanguageTool…");
    let result = tauri::async_runtime::block_on(grammar.check(&models, code, &text));
    grammar.stop();
    match result {
        Ok(issues) => {
            let units: Vec<u16> = text.encode_utf16().collect();
            let mut lines = String::new();
            for issue in &issues {
                let found = String::from_utf16_lossy(
                    &units[issue.start.min(units.len())..issue.end.min(units.len())],
                );
                lines.push_str(&format!(
                    "{}\t{}\t{}\t{}\n",
                    found,
                    issue.issue_type,
                    issue.message,
                    issue.replacements.join(", ")
                ));
            }
            out(&lines);
            i32::from(!issues.is_empty())
        }
        Err(error) => {
            eprintln!("{error}");
            1
        }
    }
}

fn models_folder() -> std::path::PathBuf {
    paths_and_settings()
        .map(|(paths, settings)| paths.models_dir(&settings))
        .unwrap_or_else(|| std::env::temp_dir().join("universal-transliterator-models"))
}

/// Progress on standard error: each stage once, downloads every 10%.
fn progress_printer() -> impl Fn(models::Progress) + Sync {
    let last = Mutex::new(String::new());
    move |progress: models::Progress| {
        let tenth = (progress.received * 10)
            .checked_div(progress.total)
            .unwrap_or(0);
        let mut line = format!("{} {}", progress.id, progress.stage);
        if let Some(message) = &progress.message {
            line.push_str(&format!(" {message}"));
        }
        if progress.total > 0 && progress.stage == "downloading" {
            line.push_str(&format!(
                " {}% of {:.1} MB",
                tenth * 10,
                progress.total as f64 / 1e6
            ));
        }
        let mut last = last.lock().expect("progress");
        if *last != line {
            eprintln!("{line}");
            *last = line;
        }
    }
}

/// `--install [WHAT…]`: downloads and checks items: groups (typing, spelling, grammar,
/// all) or item ids; the typing models when nothing is named.
fn install(ids: &[String]) -> i32 {
    let items: Vec<&models::Item> = if ids.is_empty() {
        models::group("typing").unwrap_or_default()
    } else {
        let mut items: Vec<&models::Item> = Vec::new();
        for id in ids {
            let found = models::group(id).or_else(|| models::find(id).map(|item| vec![item]));
            match found {
                Some(group) => {
                    for item in group {
                        if !items.iter().any(|known| known.id == item.id) {
                            items.push(item);
                        }
                    }
                }
                None => {
                    eprintln!("Unknown item \"{id}\". Run --models to see them.");
                    return 2;
                }
            }
        }
        items
    };
    let folder = models_folder();
    if let Err(error) = std::fs::create_dir_all(&folder) {
        eprintln!("Cannot create {}: {error}", folder.display());
        return 1;
    }
    let client = match models::download_client() {
        Ok(client) => client,
        Err(error) => {
            eprintln!("{error}");
            return 1;
        }
    };
    let store = Store::new(folder);
    let report = progress_printer();
    let mut failed = 0;
    for item in items {
        if store.is_installed(item) {
            out(&format!("{}: already installed\n", item.id));
            continue;
        }
        match tauri::async_runtime::block_on(store.install(item, &client, &report)) {
            Ok(()) => out(&format!("{}: installed\n", item.id)),
            Err(error) => {
                eprintln!("{}: {error}", item.id);
                failed += 1;
            }
        }
    }
    i32::from(failed > 0)
}

/// `--import FOLDER`: installs from files downloaded on another computer.
fn import(args: &[String]) -> i32 {
    let Some(folder) = args.first() else {
        eprintln!("Name the folder that holds the downloaded files.");
        return 2;
    };
    let report = progress_printer();
    let (imported, rejected) =
        Store::new(models_folder()).import_folder(std::path::Path::new(folder), &report);
    for id in &imported {
        out(&format!("{id}: installed\n"));
    }
    for reason in &rejected {
        eprintln!("not imported: {reason}");
    }
    if imported.is_empty() {
        eprintln!("Nothing was imported. The folder needs the exact files that --install downloads (see Setup → Download elsewhere).");
        return 1;
    }
    0
}

/// `--to hi [--exact] [TEXT…]` (reads standard input when no text is given).
fn convert(arguments: &[String]) -> i32 {
    let mut language_id = None;
    let mut text_parts = Vec::new();
    let mut options = Options::default();
    let mut index = 0;
    while index < arguments.len() {
        match arguments[index].as_str() {
            "--to" | "-t" => {
                language_id = arguments.get(index + 1).cloned();
                index += 1;
            }
            "--exact" => options.exact = true,
            "--native-digits" => options.native_digits = true,
            "--traditional" => options.traditional = true,
            "--katakana" => options.katakana = true,
            value if value.starts_with("--") => {}
            value => text_parts.push(value.to_owned()),
        }
        index += 1;
    }
    let Some(language) = language_id.as_deref().and_then(language) else {
        eprintln!("Unknown language. Run --list-languages to see the codes.");
        return 2;
    };
    let text = if text_parts.is_empty() {
        let mut input = String::new();
        if std::io::stdin()
            .take(16 * 1024 * 1024)
            .read_to_string(&mut input)
            .is_err()
        {
            eprintln!("Standard input is not UTF-8 text.");
            return 2;
        }
        input
    } else {
        text_parts.join(" ")
    };
    let (folder, learned) = match paths_and_settings() {
        Some((paths, settings)) => {
            let learned = if settings.learning_enabled {
                store::load_learned(&paths.learned_file())
            } else {
                Learned::default()
            };
            (paths.models_dir(&settings), learned)
        }
        None => (
            std::env::temp_dir().join("universal-transliterator-models"),
            Learned::default(),
        ),
    };
    options.exact = options.exact && language.supports_exact();
    let mut converter = Converter::new(
        folder,
        learned,
        None,
        Arc::new(Mutex::new(Neural::default())),
    );
    converter.prepare(language, &options);
    let rendered = converter.render(language, &text, &options);
    let (kind, status) = converter.status(language, &options);
    if kind == crate::pipeline::StatusKind::Warning {
        eprintln!("note: {status}");
    }
    out(&rendered.text);
    if !text.ends_with('\n') {
        out("\n");
    }
    0
}

fn check(failures: &mut Vec<String>, label: &str, actual: &str, expected: &str) {
    if actual == expected {
        out(&format!("PASS {label}\n"));
    } else {
        failures.push(format!("{label}: expected {expected:?}, got {actual:?}"));
    }
}

/// Checks every engine that does not need a download, and every downloaded one that is installed.
fn self_test() -> i32 {
    let started = std::time::Instant::now();
    let mut failures = Vec::new();
    match ut_keyboards::builtins() {
        Ok(layouts) if layouts.len() >= 30 => out(&format!(
            "PASS keyboard layouts: {} validated\n",
            layouts.len()
        )),
        Ok(layouts) => failures.push(format!("only {} keyboard layouts loaded", layouts.len())),
        Err(error) => failures.push(format!("keyboard validation: {error}")),
    }
    let layouts = ut_keyboards::builtins().unwrap_or_default();
    for language in LANGUAGES {
        if ut_keyboards::find(&layouts, language.keyboard).is_none() {
            failures.push(format!(
                "{} has no keyboard layout {}",
                language.id, language.keyboard
            ));
        }
    }
    let rules = [
        ("ITRANS Hindi", "namaste bhaarat", "hi", "नमस्ते भारत"),
        ("Korean", "annyeonghaseyo", "ko", "안녕하세요"),
        ("Vietnamese Telex", "tieengs Vieetj", "vi", "tiếng Việt"),
        ("Amharic", "selam", "am", "ሰላም"),
        ("Santali Ol Chiki", "johar", "sat", "ᱡᱚᱦᱟᱨ"),
        ("Russian", "privet", "ru", "привет"),
        ("Arabic", "mar7aba", "ar", "مرحبا"),
    ];
    for (label, input, id, expected) in rules {
        check(
            &mut failures,
            label,
            &ut_transliteration::transliterate(input, id),
            expected,
        );
    }
    check(
        &mut failures,
        "script conversion",
        &brahmic::convert("नमस्ते", Target::Script(IndicScript::Kannada)),
        "ನಮಸ್ತೇ",
    );
    check(
        &mut failures,
        "romanization",
        &brahmic::convert("संस्कृतम्", Target::Roman(Romanization::Iast)),
        "saṃskṛtam",
    );
    check(
        &mut failures,
        "edit-preserving merge",
        &ut_text::merge3("मेरा नाम अभिष्ट", "मेरा नाम अभीष्ट", "मेरा नाम अभिष्ट है"),
        "मेरा नाम अभीष्ट है",
    );
    check(
        &mut failures,
        "romaji to kana",
        &ut_kana::romaji_to_hiragana("konnichiha"),
        "こんにちは",
    );

    let folder = paths_and_settings()
        .map(|(paths, settings)| paths.models_dir(&settings))
        .unwrap_or_else(|| std::env::temp_dir().join("universal-transliterator-models"));
    let store = Store::new(folder.clone());
    let models_folder = folder.clone();
    let mut converter = Converter::new(
        folder,
        Learned::default(),
        None,
        Arc::new(Mutex::new(Neural::default())),
    );
    let options = Options::default();
    let installed = |id: &str| models::find(id).is_some_and(|item| store.is_installed(item));

    if installed("runtime") && installed("indicxlit") {
        if let Some(hindi) = language("hi") {
            let rendered = converter.render(hindi, "Abhisht Srivastava {VITM}", &options);
            check(
                &mut failures,
                "IndicXlit (AI) Hindi",
                &rendered.text,
                "अभिष्ट श्रीवास्तव VITM",
            );
        }
    } else {
        out("SKIP IndicXlit: not installed (Setup downloads it)\n");
    }
    if installed("zh-hans") {
        if let Some(chinese) = language("zh") {
            check(
                &mut failures,
                "Mandarin (simplified)",
                &converter.render(chinese, "ni hao, shijie", &options).text,
                "你好，世界",
            );
        }
    } else {
        out("SKIP Mandarin: not installed\n");
    }
    if installed("ja") {
        if let Some(japanese) = language("ja") {
            check(
                &mut failures,
                "Japanese sentence",
                &converter
                    .render(japanese, "watashi ha gakusei desu.", &options)
                    .text,
                "私は学生です。",
            );
        }
    } else {
        out("SKIP Japanese dictionary: not installed\n");
    }

    // Spelling: every installed dictionary loads, and two of them find a mistake.
    let dictionaries: Vec<&models::Item> = models::group("spelling")
        .unwrap_or_default()
        .into_iter()
        .filter(|item| store.is_installed(item))
        .collect();
    if dictionaries.is_empty() {
        out("SKIP spelling: no dictionary installed\n");
    } else {
        let speller = crate::spell::Speller::default();
        let no_words = std::env::temp_dir().join("universal-transliterator-no-own-words");
        let mut loaded = 0;
        for item in &dictionaries {
            match speller.suggest(&models_folder, item.id, "a") {
                Ok(_) => loaded += 1,
                Err(error) => failures.push(format!("{} dictionary: {error}", item.name)),
            }
        }
        out(&format!(
            "PASS spelling: {loaded} of {} dictionaries load\n",
            dictionaries.len()
        ));
        for (id, text, wrong) in [
            ("spell-hi", "संग्रहलय में विज्ञान", "संग्रहलय"),
            ("spell-en-GB", "The colour of the musem", "musem"),
        ] {
            if !installed(id) {
                continue;
            }
            let found: Vec<String> = speller
                .check(&models_folder, &no_words, id, text)
                .map(|list| list.into_iter().map(|m| m.word).collect())
                .unwrap_or_default();
            check(
                &mut failures,
                &format!("spelling ({id})"),
                &found.join(" "),
                wrong,
            );
        }
    }
    if crate::grammar::installed(&models_folder).is_some() {
        out("INFO LanguageTool is installed (check it with --grammar en \"This are a test.\")\n");
    }

    let temporary = std::env::temp_dir().join(format!(
        "universal-transliterator-self-test-{}",
        std::process::id()
    ));
    let _ = std::fs::create_dir_all(&temporary);
    let text_path = temporary.join("roundtrip.txt");
    match store::atomic_write(&text_path, "বাংলা 日本語 中文".as_bytes(), true, true)
        .and_then(|()| store::read_utf8(&text_path))
    {
        Ok(text) if text == "বাংলা 日本語 中文" => {
            out("PASS atomic UTF-8 storage\n")
        }
        Ok(_) => failures.push("UTF-8 storage changed the text".into()),
        Err(error) => failures.push(format!("UTF-8 storage: {error}")),
    }
    let docx = temporary.join("self-test.docx");
    match ut_export::write_docx(&docx, "বাংলা\n日本語\n中文", false) {
        Ok(()) if docx.metadata().map(|m| m.len() > 0).unwrap_or(false) => {
            out("PASS DOCX export\n")
        }
        Ok(()) => failures.push("DOCX export was empty".into()),
        Err(error) => failures.push(format!("DOCX export: {error}")),
    }
    let _ = std::fs::remove_dir_all(&temporary);
    if failures.is_empty() {
        out(&format!(
            "SELF-TEST PASSED in {} ms\n",
            started.elapsed().as_millis()
        ));
        0
    } else {
        for failure in failures {
            eprintln!("FAIL {failure}");
        }
        eprintln!("SELF-TEST FAILED in {} ms", started.elapsed().as_millis());
        1
    }
}
