//! The conversion pipeline: tokenizes Roman input, converts every word with the
//! language's engine (IndicXlit, the Pinyin and Japanese dictionaries, or rules),
//! applies the person's learned choices, and reports where each word landed in
//! the output so alternatives can be offered for any word.

use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use serde::Serialize;
use ut_transliteration::common::common_spelling;
use ut_transliteration::tokenize::{tokenize, TokenKind};
use ut_transliteration::{
    exact_indic, normalize_pinyin_input, punctuate, rule_candidates, word_rule, Engine,
    LanguageInfo, Script,
};

use crate::ai::{self, XlitClient, XlitFiles};
use crate::models;
use crate::store::Learned;

/// Longest Pinyin run converted in one piece.
const MAX_PINYIN_SEGMENT: usize = 60;
/// Longest kana phrase converted in one piece.
const MAX_KANA_SEGMENT: usize = 120;
const MAX_CACHE_ENTRIES: usize = 60_000;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Options {
    /// Exact (ITRANS / IAST) mode for Indic languages.
    pub exact: bool,
    pub native_digits: bool,
    /// Traditional Chinese instead of simplified.
    pub traditional: bool,
    /// Katakana for Japanese (no kanji conversion).
    pub katakana: bool,
}

/// Where one Roman word went.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WordSpan {
    /// Character range in the Roman text.
    pub roman: Range<usize>,
    /// Character range in the rendered output.
    pub output: Range<usize>,
    /// Lookup key (normalized Roman word).
    pub key: String,
    /// The word exactly as typed.
    pub word: String,
    /// The text currently used for this word.
    pub text: String,
    /// Waiting for the AI model.
    pub pending: bool,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Rendered {
    pub text: String,
    pub words: Vec<WordSpan>,
    pub pending: usize,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Candidate {
    pub text: String,
    /// Short label shown next to special alternatives.
    pub hint: &'static str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum StatusKind {
    Ready,
    Busy,
    Warning,
}

/// What the AI model has answered, shared with the thread that receives answers.
#[derive(Default)]
pub struct Neural {
    cache: HashMap<String, HashMap<String, Vec<String>>>,
    pending: HashSet<(String, String)>,
    /// Words of the latest text still waiting for the model, by model.
    wanted: HashSet<(String, String)>,
    ready: bool,
    error: Option<String>,
}

impl Neural {
    /// Stores an answer; true when something changed.
    pub fn accept(&mut self, answer: ai::Answer) -> bool {
        for word in &answer.words {
            self.pending.remove(&(answer.lang.clone(), word.clone()));
        }
        let cache = self.cache.entry(answer.lang).or_default();
        if cache.len() > MAX_CACHE_ENTRIES {
            cache.clear();
        }
        match answer.result {
            Ok(words) => {
                self.ready = true;
                self.error = None;
                cache.extend(words);
            }
            Err(error) => {
                self.error = Some(error);
                for word in answer.words {
                    cache.entry(word).or_default();
                }
            }
        }
        true
    }

    pub fn has_pending(&self) -> bool {
        !self.pending.is_empty()
    }

    /// Keeps the queued words the latest text still needs; the others (words typed
    /// on the way to a longer one, or deleted) are no longer pending.
    pub fn triage(&mut self, lang: &str, words: Vec<String>) -> Vec<String> {
        let mut kept = Vec::with_capacity(words.len());
        for word in words {
            let key = (lang.to_owned(), word);
            if self.wanted.contains(&key) {
                kept.push(key.1);
            } else {
                self.pending.remove(&key);
            }
        }
        kept
    }
}

/// A dictionary loaded once, or why it could not be.
enum Loaded<T> {
    Missing,
    Ready(Arc<T>),
    Failed(String),
}

pub struct Converter {
    models: PathBuf,
    /// The installed IndicXlit files, looked up once per models folder.
    files: Option<XlitFiles>,
    xlit: Option<XlitClient>,
    /// True for the command line: the model runs in this process when needed.
    inline: bool,
    pub neural: Arc<Mutex<Neural>>,
    zh_hans: Option<Loaded<ut_pinyin::Dictionary>>,
    zh_hant: Option<Loaded<ut_pinyin::Dictionary>>,
    ja: Option<Loaded<ut_kana::Dictionary>>,
    zh_primary: HashMap<(bool, String), String>,
    zh_alternatives: HashMap<(bool, String), Vec<String>>,
    ja_primary: HashMap<(bool, String), String>,
    ja_alternatives: HashMap<(bool, String), Vec<String>>,
    rules_cache: HashMap<(&'static str, String), Vec<String>>,
    pub learned: Learned,
}

impl Converter {
    /// `xlit` sends AI requests to the worker (the window); without it the model
    /// runs in this process when a render needs it (the command line).
    pub fn new(
        models: PathBuf,
        learned: Learned,
        xlit: Option<XlitClient>,
        neural: Arc<Mutex<Neural>>,
    ) -> Self {
        let inline = xlit.is_none();
        let files = installed_xlit(&models);
        Self {
            models,
            files,
            xlit,
            inline,
            neural,
            zh_hans: None,
            zh_hant: None,
            ja: None,
            zh_primary: HashMap::new(),
            zh_alternatives: HashMap::new(),
            ja_primary: HashMap::new(),
            ja_alternatives: HashMap::new(),
            rules_cache: HashMap::new(),
            learned,
        }
    }

    /// Points the converter at another models folder (or the same one after an
    /// install), forgetting dictionaries and conversions made with the old ones.
    pub fn set_models_dir(&mut self, models: PathBuf) {
        self.models = models;
        self.reload();
    }

    pub fn models_dir(&self) -> &Path {
        &self.models
    }

    pub fn reload(&mut self) {
        self.files = installed_xlit(&self.models);
        self.zh_hans = None;
        self.zh_hant = None;
        self.ja = None;
        self.zh_primary.clear();
        self.zh_alternatives.clear();
        self.ja_primary.clear();
        self.ja_alternatives.clear();
        let mut neural = self.neural.lock().expect("neural state");
        neural.error = None;
        neural
            .cache
            .retain(|_, words| words.values().all(|list| !list.is_empty()));
    }

    fn store(&self) -> models::Store {
        models::Store::new(self.models.clone())
    }

    /// The IndicXlit files, when the model and the runtime are installed.
    pub fn xlit_files(&self) -> Option<XlitFiles> {
        self.files.clone()
    }

    fn pinyin(&mut self, traditional: bool) -> Result<Arc<ut_pinyin::Dictionary>, String> {
        let (id, table) = if traditional {
            ("zh-hant", models::TRADITIONAL_TABLE)
        } else {
            ("zh-hans", models::SIMPLIFIED_TABLE)
        };
        let path = self.store().file(id, table);
        let slot = if traditional {
            &mut self.zh_hant
        } else {
            &mut self.zh_hans
        };
        if slot.is_none() {
            *slot = Some(match path {
                None => Loaded::Missing,
                Some(path) => match std::fs::read(&path)
                    .map_err(|error| error.to_string())
                    .and_then(|bytes| ut_pinyin::Dictionary::from_bytes(&bytes))
                {
                    Ok(dictionary) => Loaded::Ready(Arc::new(dictionary)),
                    Err(error) => Loaded::Failed(error),
                },
            });
        }
        match slot.as_ref().expect("just loaded") {
            Loaded::Ready(dictionary) => Ok(dictionary.clone()),
            Loaded::Missing => Err("the Mandarin dictionary is not installed".into()),
            Loaded::Failed(error) => Err(error.clone()),
        }
    }

    fn japanese(&mut self) -> Result<Arc<ut_kana::Dictionary>, String> {
        if self.ja.is_none() {
            self.ja = Some(match self.store().file("ja", models::JAPANESE_TABLE) {
                None => Loaded::Missing,
                Some(path) => match std::fs::read(&path)
                    .map_err(|error| error.to_string())
                    .and_then(ut_kana::Dictionary::from_bytes)
                {
                    Ok(dictionary) => Loaded::Ready(Arc::new(dictionary)),
                    Err(error) => Loaded::Failed(error),
                },
            });
        }
        match self.ja.as_ref().expect("just loaded") {
            Loaded::Ready(dictionary) => Ok(dictionary.clone()),
            Loaded::Missing => Err("the Japanese dictionary is not installed".into()),
            Loaded::Failed(error) => Err(error.clone()),
        }
    }

    /// Loads the dictionary a language needs ahead of the first word.
    pub fn prepare(&mut self, language: &LanguageInfo, options: &Options) {
        match language.engine {
            Engine::Rime => {
                let _ = self.pinyin(options.traditional);
            }
            Engine::Kkc if !options.katakana => {
                let _ = self.japanese();
            }
            Engine::Neural { model } if !options.exact => {
                // Starts the worker and loads the model in the background.
                if let (Some(client), Some(files)) = (&self.xlit, self.xlit_files()) {
                    let mut neural = self.neural.lock().expect("neural state");
                    let key = (model.to_string(), "namaste".to_string());
                    if !neural.ready && !neural.pending.contains(&key) {
                        neural.pending.insert(key);
                        client.request(files, model, vec!["namaste".into()]);
                    }
                }
            }
            _ => {}
        }
    }

    /// A line for the status bar: how this language is being converted.
    pub fn status(&mut self, language: &LanguageInfo, options: &Options) -> (StatusKind, String) {
        match language.engine {
            Engine::Neural { .. } if options.exact => (
                StatusKind::Ready,
                "Exact ITRANS / IAST rules · offline".into(),
            ),
            Engine::Neural { .. } => {
                if self.xlit_files().is_none() {
                    return (
                        StatusKind::Warning,
                        "IndicXlit is not installed: using the exact ITRANS rules. Install it in Setup.".into(),
                    );
                }
                let neural = self.neural.lock().expect("neural state");
                match (&neural.error, neural.ready) {
                    (Some(error), _) => (
                        StatusKind::Warning,
                        format!("AI model unavailable ({error}); using ITRANS rules"),
                    ),
                    (None, false) if !self.inline => {
                        (StatusKind::Busy, "Loading the offline AI model…".into())
                    }
                    _ => (
                        StatusKind::Ready,
                        "AI4Bharat IndicXlit · running on this computer".into(),
                    ),
                }
            }
            Engine::Rime => match self.pinyin(options.traditional) {
                Ok(_) => (
                    StatusKind::Ready,
                    "Rime Pinyin dictionaries · offline".into(),
                ),
                Err(error) => (
                    StatusKind::Warning,
                    format!("Pinyin is kept as typed: {error}. Install it in Setup."),
                ),
            },
            Engine::Kkc if options.katakana => (StatusKind::Ready, "Katakana · offline".into()),
            Engine::Kkc => match self.japanese() {
                Ok(_) => (
                    StatusKind::Ready,
                    "Mozc dictionary kana–kanji conversion · offline".into(),
                ),
                Err(error) => (
                    StatusKind::Warning,
                    format!("Kana only: {error}. Install it in Setup."),
                ),
            },
            Engine::Rules => (
                StatusKind::Ready,
                "Rule-based transliteration · offline".into(),
            ),
            Engine::Keyboard => (
                StatusKind::Ready,
                "Direct typing: use the on-screen keyboard or your system layout".into(),
            ),
        }
    }

    /// Namespace for learned choices.
    pub fn namespace(language: &LanguageInfo, options: &Options) -> String {
        match language.engine {
            Engine::Neural { .. } if options.exact => format!("{}+exact", language.id),
            Engine::Rime if options.traditional => "zh-hant".into(),
            Engine::Rime => "zh-hans".into(),
            Engine::Kkc if options.katakana => "ja+katakana".into(),
            _ => language.id.into(),
        }
    }

    fn key(language: &LanguageInfo, options: &Options, word: &str) -> String {
        match language.engine {
            Engine::Neural { .. } if options.exact => word.to_owned(),
            Engine::Neural { .. } => word.to_ascii_lowercase(),
            Engine::Kkc => romaji_key(word),
            Engine::Rime => pinyin_key(word),
            Engine::Rules | Engine::Keyboard => word.to_owned(),
        }
    }

    /// Converts the whole Roman text.
    pub fn render(
        &mut self,
        language: &'static LanguageInfo,
        roman: &str,
        options: &Options,
    ) -> Rendered {
        let (mut rendered, to_request) = self.render_once(language, roman, options);
        if to_request.is_empty() {
            return rendered;
        }
        let model = match language.engine {
            Engine::Neural { model } => model,
            _ => return rendered,
        };
        let Some(files) = self.xlit_files() else {
            return rendered;
        };
        {
            let mut neural = self.neural.lock().expect("neural state");
            neural.wanted = rendered
                .words
                .iter()
                .filter(|span| span.pending)
                .map(|span| (model.to_owned(), span.key.clone()))
                .collect();
            neural.wanted.extend(
                to_request
                    .iter()
                    .map(|word| (model.to_owned(), word.clone())),
            );
        }
        if self.inline {
            // The command line: run the model here, then render again.
            let answer = ai::run_inline(&files, model, &to_request);
            self.neural
                .lock()
                .expect("neural state")
                .accept(ai::Answer {
                    lang: model.into(),
                    words: to_request,
                    result: answer,
                });
            rendered = self.render_once(language, roman, options).0;
        } else if let Some(client) = &self.xlit {
            for chunk in to_request.chunks(ai::MAX_WORDS_PER_REQUEST) {
                if !client.request(files.clone(), model, chunk.to_vec()) {
                    let mut neural = self.neural.lock().expect("neural state");
                    for word in chunk {
                        neural.pending.remove(&(model.to_owned(), word.clone()));
                    }
                }
            }
        }
        rendered
    }

    fn render_once(
        &mut self,
        language: &'static LanguageInfo,
        roman: &str,
        options: &Options,
    ) -> (Rendered, Vec<String>) {
        let rule = word_rule(language, options.exact);
        let tokens = tokenize(roman, &rule);
        let namespace = Self::namespace(language, options);
        let mut rendered = Rendered {
            text: String::with_capacity(roman.len() * 2),
            ..Rendered::default()
        };
        let mut output_chars = 0usize;
        let mut roman_chars = 0usize;
        let mut to_request: Vec<String> = Vec::new();
        let drop_spaces = matches!(language.script, Script::Han | Script::Japanese);
        for token in tokens {
            let token_chars = roman[token.start..token.end].chars().count();
            match token.kind {
                TokenKind::Word => {
                    let word = token.text(roman);
                    let key = Self::key(language, options, word);
                    let learned = self.learned.get(&namespace, &key).cloned();
                    let (text, pending) = match learned {
                        Some(choice) => {
                            // Keep the model's alternatives available for the bar.
                            self.ensure_requested(language, options, &key, &mut to_request);
                            (choice, false)
                        }
                        None => self.primary(language, options, word, &key, &mut to_request),
                    };
                    let start = output_chars;
                    output_chars += text.chars().count();
                    rendered.text.push_str(&text);
                    rendered.pending += usize::from(pending);
                    rendered.words.push(WordSpan {
                        roman: roman_chars..roman_chars + token_chars,
                        output: start..output_chars,
                        key,
                        word: word.to_owned(),
                        text,
                        pending,
                    });
                }
                TokenKind::Text => {
                    let mut text = punctuate(language, token.text(roman), options.native_digits);
                    if drop_spaces {
                        text.retain(|ch| ch != ' ' && ch != '\t');
                    }
                    output_chars += text.chars().count();
                    rendered.text.push_str(&text);
                }
                TokenKind::Protected => {
                    let text = token.inner(roman);
                    output_chars += text.chars().count();
                    rendered.text.push_str(text);
                }
            }
            roman_chars += token_chars;
        }
        (rendered, to_request)
    }

    /// Queues a word for the AI model if its alternatives are not known yet.
    fn ensure_requested(
        &mut self,
        language: &LanguageInfo,
        options: &Options,
        key: &str,
        to_request: &mut Vec<String>,
    ) {
        let Engine::Neural { model } = language.engine else {
            return;
        };
        if options.exact || self.files.is_none() {
            return;
        }
        let mut neural = self.neural.lock().expect("neural state");
        if neural.error.is_some() && !self.inline {
            return;
        }
        let cached = neural
            .cache
            .get(model)
            .is_some_and(|cache| cache.contains_key(key));
        let pending_key = (model.to_owned(), key.to_owned());
        if !cached && !neural.pending.contains(&pending_key) {
            neural.pending.insert(pending_key);
            to_request.push(key.to_owned());
        }
    }

    /// The engine's own first choice for a word (ignoring learned choices).
    /// The flag is true while the AI model has not answered yet.
    fn primary(
        &mut self,
        language: &'static LanguageInfo,
        options: &Options,
        word: &str,
        key: &str,
        to_request: &mut Vec<String>,
    ) -> (String, bool) {
        match language.engine {
            Engine::Neural { model } if !options.exact => {
                if let Some(common) = common_spelling(language.id, key) {
                    self.ensure_requested(language, options, key, to_request);
                    return (common.to_owned(), false);
                }
                if self.files.is_none() {
                    return (neural_fallback(language, key), false);
                }
                let mut neural = self.neural.lock().expect("neural state");
                if let Some(candidates) = neural.cache.get(model).and_then(|cache| cache.get(key)) {
                    return match candidates.first() {
                        Some(first) => (first.clone(), false),
                        None => (neural_fallback(language, key), false),
                    };
                }
                if neural.error.is_some() && !self.inline {
                    return (neural_fallback(language, key), false);
                }
                let pending_key = (model.to_owned(), key.to_owned());
                if !neural.pending.contains(&pending_key) {
                    neural.pending.insert(pending_key);
                    to_request.push(key.to_owned());
                }
                (neural_fallback(language, key), true)
            }
            Engine::Neural { .. } => (
                exact_indic(language, word).unwrap_or_else(|| word.to_owned()),
                false,
            ),
            Engine::Rime => (
                self.zh_convert(key, options.traditional)
                    .unwrap_or_else(|| word.to_owned()),
                false,
            ),
            Engine::Kkc => (self.ja_convert(key, options.katakana), false),
            Engine::Rules => (
                self.rules(language, word)
                    .first()
                    .cloned()
                    .unwrap_or_else(|| word.to_owned()),
                false,
            ),
            Engine::Keyboard => (word.to_owned(), false),
        }
    }

    fn rules(&mut self, language: &'static LanguageInfo, word: &str) -> Vec<String> {
        let key = (language.id, word.to_owned());
        if let Some(cached) = self.rules_cache.get(&key) {
            return cached.clone();
        }
        let candidates = rule_candidates(language, word);
        if self.rules_cache.len() > MAX_CACHE_ENTRIES {
            self.rules_cache.clear();
        }
        self.rules_cache.insert(key, candidates.clone());
        candidates
    }

    /// Alternatives for one word, the current choice included. `None` while the
    /// AI model is still working on the word.
    pub fn alternatives(
        &mut self,
        language: &'static LanguageInfo,
        options: &Options,
        span: &WordSpan,
    ) -> Option<Vec<Candidate>> {
        let mut list: Vec<Candidate> = Vec::new();
        let plain = |text: String| Candidate { text, hint: "" };
        match language.engine {
            Engine::Neural { model } if !options.exact => {
                let common = common_spelling(language.id, &span.key);
                let cached = {
                    let neural = self.neural.lock().expect("neural state");
                    neural
                        .cache
                        .get(model)
                        .and_then(|cache| cache.get(&span.key))
                        .cloned()
                };
                if cached.is_none() && common.is_none() && self.xlit_files().is_some() {
                    return None;
                }
                list.extend(common.map(|text| plain(text.to_owned())));
                list.extend(cached.into_iter().flatten().map(plain));
                // Capitals inside a word ("maaDuttEne") are intentional ITRANS;
                // a capital first letter is usually just sentence case.
                let intentional_case = span.word.chars().skip(1).any(char::is_uppercase);
                let reading = if intentional_case {
                    &span.word
                } else {
                    &span.key
                };
                if let Some(exact) = exact_indic(language, reading) {
                    list.push(Candidate {
                        text: exact,
                        hint: "ITRANS",
                    });
                }
            }
            Engine::Neural { .. } => {
                if let Some(exact) = exact_indic(language, &span.word) {
                    list.push(plain(exact));
                }
            }
            Engine::Rime => list.extend(
                self.zh_alternatives(&span.key, options.traditional)
                    .into_iter()
                    .map(plain),
            ),
            Engine::Kkc => list.extend(
                self.ja_alternatives(&span.key, options.katakana)
                    .into_iter()
                    .map(plain),
            ),
            Engine::Rules => list.extend(self.rules(language, &span.word).into_iter().map(plain)),
            Engine::Keyboard => {}
        }
        if !list.iter().any(|candidate| candidate.text == span.text) {
            list.insert(
                0,
                Candidate {
                    text: span.text.clone(),
                    hint: "chosen",
                },
            );
        }
        list.push(Candidate {
            text: span.word.clone(),
            hint: "as typed",
        });
        let mut seen = HashSet::new();
        list.retain(|candidate| !candidate.text.is_empty() && seen.insert(candidate.text.clone()));
        list.truncate(9);
        Some(list)
    }

    /// Records a chosen alternative. Choosing the engine's own first choice forgets
    /// the learned entry instead.
    pub fn choose(
        &mut self,
        language: &'static LanguageInfo,
        options: &Options,
        span: &WordSpan,
        text: &str,
    ) {
        let namespace = Self::namespace(language, options);
        let mut ignored = Vec::new();
        let (default, _) = self.primary(language, options, &span.word, &span.key, &mut ignored);
        if let Some(model) = language.neural_model() {
            let mut neural = self.neural.lock().expect("neural state");
            for word in ignored {
                neural.pending.remove(&(model.to_owned(), word));
            }
        }
        if default == text {
            self.learned.remove(&namespace, &span.key);
        } else {
            self.learned.set(&namespace, &span.key, text);
        }
    }

    // --- Mandarin -------------------------------------------------------------

    fn zh_convert(&mut self, key: &str, traditional: bool) -> Option<String> {
        if let Some(cached) = self.zh_primary.get(&(traditional, key.to_owned())) {
            return Some(cached.clone());
        }
        let dictionary = self.pinyin(traditional).ok()?;
        let output: String = split_pinyin(key)
            .iter()
            .map(|piece| dictionary.convert(piece))
            .collect();
        if self.zh_primary.len() > MAX_CACHE_ENTRIES {
            self.zh_primary.clear();
        }
        self.zh_primary
            .insert((traditional, key.to_owned()), output.clone());
        Some(output)
    }

    fn zh_alternatives(&mut self, key: &str, traditional: bool) -> Vec<String> {
        if let Some(cached) = self.zh_alternatives.get(&(traditional, key.to_owned())) {
            return cached.clone();
        }
        let mut list = Vec::new();
        if key.len() <= MAX_PINYIN_SEGMENT {
            if let Ok(dictionary) = self.pinyin(traditional) {
                list = dictionary.candidates(key, 9);
            }
        }
        if self.zh_alternatives.len() > MAX_CACHE_ENTRIES {
            self.zh_alternatives.clear();
        }
        self.zh_alternatives
            .insert((traditional, key.to_owned()), list.clone());
        list
    }

    // --- Japanese -------------------------------------------------------------

    fn ja_convert(&mut self, key: &str, katakana: bool) -> String {
        if let Some(cached) = self.ja_primary.get(&(katakana, key.to_owned())) {
            return cached.clone();
        }
        let kana = ut_kana::romaji_to_hiragana(key);
        let text = if katakana {
            ut_kana::hiragana_to_katakana(&kana)
        } else {
            match self.japanese() {
                Ok(dictionary) => split_kana(&kana)
                    .iter()
                    .map(|piece| dictionary.convert(piece))
                    .collect(),
                Err(_) => kana,
            }
        };
        if self.ja_primary.len() > MAX_CACHE_ENTRIES {
            self.ja_primary.clear();
        }
        self.ja_primary
            .insert((katakana, key.to_owned()), text.clone());
        text
    }

    /// Whole-phrase alternatives: for each of the first segments of the
    /// conversion, the phrase with that segment spelt another way.
    fn ja_alternatives(&mut self, key: &str, katakana: bool) -> Vec<String> {
        if let Some(cached) = self.ja_alternatives.get(&(katakana, key.to_owned())) {
            return cached.clone();
        }
        let primary = self.ja_convert(key, katakana);
        let kana = ut_kana::romaji_to_hiragana(key);
        let mut list = vec![primary.clone()];
        if katakana {
            list.push(kana.clone());
        } else if let Ok(dictionary) = self.japanese() {
            if kana.chars().count() <= MAX_KANA_SEGMENT {
                let (segments, options) = dictionary.alternatives(&kana, 5);
                let longest = options.iter().map(Vec::len).max().unwrap_or(0);
                for round in 0..longest {
                    for (index, choices) in options.iter().enumerate().take(4) {
                        if round >= if index == 0 { 5 } else { 3 } {
                            continue;
                        }
                        if let Some(choice) = choices.get(round) {
                            let phrase: String = segments
                                .iter()
                                .enumerate()
                                .map(|(at, segment)| {
                                    if at == index {
                                        choice.as_str()
                                    } else {
                                        segment.text.as_str()
                                    }
                                })
                                .collect();
                            list.push(phrase);
                        }
                    }
                }
            }
            list.push(kana.clone());
            list.push(ut_kana::hiragana_to_katakana(&kana));
        }
        let mut seen = HashSet::new();
        list.retain(|item| !item.is_empty() && seen.insert(item.clone()));
        list.truncate(8);
        self.ja_alternatives
            .insert((katakana, key.to_owned()), list.clone());
        list
    }
}

/// The IndicXlit files in a models folder, when the model and the runtime are installed.
pub fn installed_xlit(models: &Path) -> Option<XlitFiles> {
    let store = models::Store::new(models.to_path_buf());
    Some(XlitFiles {
        runtime: store.file("runtime", models::RUNTIME_LIBRARY)?,
        encoder: store.file("indicxlit", "indicxlit_encoder.onnx")?,
        decoder: store.file("indicxlit", "indicxlit_decoder_v2.onnx")?,
        vocab: store.file("indicxlit", "vocab.json")?,
    })
}

fn neural_fallback(language: &LanguageInfo, key: &str) -> String {
    exact_indic(language, key).unwrap_or_else(|| key.to_owned())
}

/// Lowercase ASCII Pinyin; spaces and apostrophes both mark syllable breaks.
pub fn pinyin_key(word: &str) -> String {
    let mut key = String::with_capacity(word.len());
    for ch in normalize_pinyin_input(word).chars() {
        match ch {
            ch if ch.is_ascii_alphabetic() => key.push(ch.to_ascii_lowercase()),
            'ü' | 'Ü' => key.push('v'),
            '\'' | '’' | ' ' | '\t' if !key.is_empty() && !key.ends_with('\'') => key.push('\''),
            _ => {}
        }
    }
    while key.ends_with('\'') {
        key.pop();
    }
    key
}

/// Lowercase romaji without spaces. A space after "n" before a vowel, "y" or
/// "n" means ん ("kin en" → "kin'en", "takusan no" → たくさんの).
pub fn romaji_key(word: &str) -> String {
    let lower = word.to_ascii_lowercase();
    let chars: Vec<char> = lower.chars().collect();
    let mut key = String::with_capacity(lower.len());
    for (index, ch) in chars.iter().enumerate() {
        if *ch == ' ' || *ch == '\t' {
            let before_n =
                index > 0 && chars[index - 1] == 'n' && (index < 2 || chars[index - 2] != 'n');
            let next = chars[index + 1..]
                .iter()
                .find(|value| **value != ' ' && **value != '\t');
            if before_n
                && next
                    .is_some_and(|value| matches!(value, 'a' | 'i' | 'u' | 'e' | 'o' | 'y' | 'n'))
            {
                key.push('\'');
            }
            continue;
        }
        key.push(*ch);
    }
    key
}

/// Long Pinyin runs are converted in pieces, cut at syllable breaks.
fn split_pinyin(key: &str) -> Vec<String> {
    if key.len() <= MAX_PINYIN_SEGMENT {
        return vec![key.to_owned()];
    }
    let mut pieces = Vec::new();
    let mut rest = key;
    while rest.len() > MAX_PINYIN_SEGMENT {
        // An apostrophe is a sure break; otherwise cut before an initial consonant.
        let window = &rest[..MAX_PINYIN_SEGMENT];
        let cut = window
            .rfind('\'')
            .filter(|at| *at > MAX_PINYIN_SEGMENT / 2)
            .map(|at| at + 1)
            .or_else(|| {
                (MAX_PINYIN_SEGMENT / 2..MAX_PINYIN_SEGMENT)
                    .rev()
                    .find(|&at| {
                        matches!(
                            rest.as_bytes()[at],
                            b'b' | b'p'
                                | b'm'
                                | b'f'
                                | b'd'
                                | b't'
                                | b'l'
                                | b'k'
                                | b'h'
                                | b'j'
                                | b'q'
                                | b'x'
                                | b'z'
                                | b'c'
                                | b's'
                                | b'w'
                                | b'y'
                        )
                    })
            })
            .unwrap_or(MAX_PINYIN_SEGMENT);
        pieces.push(rest[..cut].to_owned());
        rest = &rest[cut..];
    }
    if !rest.is_empty() {
        pieces.push(rest.to_owned());
    }
    pieces
}

/// Long kana phrases are converted in pieces, cut after a sentence end.
fn split_kana(kana: &str) -> Vec<String> {
    let chars: Vec<char> = kana.chars().collect();
    if chars.len() <= MAX_KANA_SEGMENT {
        return vec![kana.to_owned()];
    }
    chars
        .chunks(MAX_KANA_SEGMENT)
        .map(|chunk| chunk.iter().collect())
        .collect()
}

#[cfg(test)]
mod tests {

    #[test]
    fn triage_drops_words_no_longer_in_the_text() {
        let mut neural = Neural::default();
        let key = |word: &str| ("hi".to_string(), word.to_string());
        neural.pending.insert(key("kar"));
        neural.pending.insert(key("karta"));
        neural.wanted.insert(key("karta"));
        let kept = neural.triage("hi", vec!["kar".into(), "karta".into()]);
        assert_eq!(kept, ["karta"]);
        assert!(!neural.pending.contains(&key("kar")));
        assert!(neural.pending.contains(&key("karta")));
    }

    use super::*;
    use ut_transliteration::language;

    fn converter() -> Converter {
        let dir = std::env::temp_dir().join(format!("ut-pipeline-{}", std::process::id()));
        Converter::new(
            dir,
            Learned::default(),
            None,
            Arc::new(Mutex::new(Neural::default())),
        )
    }

    #[test]
    fn rules_languages_render_with_spans() {
        let mut c = converter();
        let russian = language("ru").unwrap();
        let rendered = c.render(russian, "privet, mir", &Options::default());
        assert_eq!(rendered.text, "привет, мир");
        assert_eq!(rendered.words.len(), 2);
        assert_eq!(rendered.words[1].roman, 8..11);
        assert_eq!(rendered.words[1].output, 8..11);
    }

    #[test]
    fn hindi_without_the_model_uses_exact_rules_and_common_words() {
        let mut c = converter();
        let hindi = language("hi").unwrap();
        let rendered = c.render(hindi, "main bhaarat", &Options::default());
        assert_eq!(rendered.text, "मैं भारत");
        assert_eq!(rendered.pending, 0);
    }

    #[test]
    fn learned_choices_win_and_can_be_undone() {
        let mut c = converter();
        let russian = language("ru").unwrap();
        let options = Options::default();
        let rendered = c.render(russian, "mir", &options);
        let span = rendered.words[0].clone();
        c.choose(russian, &options, &span, "МИР");
        assert_eq!(c.render(russian, "mir", &options).text, "МИР");
        c.choose(russian, &options, &span, "мир");
        assert!(c.learned.is_empty());
    }

    #[test]
    fn japanese_without_the_dictionary_gives_kana() {
        let mut c = converter();
        let japanese = language("ja").unwrap();
        assert_eq!(
            c.render(japanese, "konnichiha", &Options::default()).text,
            "こんにちは"
        );
        let katakana = Options {
            katakana: true,
            ..Options::default()
        };
        assert_eq!(c.render(japanese, "ra-men", &katakana).text, "ラーメン");
    }

    #[test]
    fn keys() {
        assert_eq!(pinyin_key("Nǐ hǎo"), "ni'hao");
        assert_eq!(pinyin_key("xi'an"), "xi'an");
        assert_eq!(pinyin_key("lǜ  se "), "lv'se");
        assert_eq!(romaji_key("kin en"), "kin'en");
        assert_eq!(romaji_key("Watashi ha"), "watashiha");
        assert_eq!(romaji_key("takusan no hito"), "takusan'nohito");
    }

    #[test]
    fn long_pinyin_is_split_at_breaks() {
        let long = "wo'xiang'qu'bei'jing'".repeat(8);
        let pieces = split_pinyin(&long);
        assert!(pieces.iter().all(|piece| piece.len() <= MAX_PINYIN_SEGMENT));
        assert_eq!(pieces.concat(), long);
    }
}
