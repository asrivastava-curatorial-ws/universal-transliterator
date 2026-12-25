//! Spelling with Hunspell dictionaries, in pure Rust (spellbook), and the clean-up
//! that makes LibreOffice's dictionaries load reliably: every file becomes UTF-8,
//! affix blocks get the number of rows they really have, and numeric flags are
//! made valid.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

use serde::Serialize;
use unicode_segmentation::UnicodeSegmentation;

use crate::models::{self, Store, SPELLING_AFF, SPELLING_DIC};

/// Cached answers per dictionary before the cache starts again.
const CACHE_LIMIT: usize = 200_000;
/// The largest text checked at once.
pub const MAX_TEXT: usize = 2_000_000;
const MAX_SUGGESTIONS: usize = 8;

// ------------------------------------------------------------- clean-up --

/// Hunspell's SET names, as encoding_rs labels.
fn encoding_for(label: &str) -> &'static encoding_rs::Encoding {
    let lower = label.trim().to_ascii_lowercase();
    let label = if let Some(number) = lower.strip_prefix("iso8859-") {
        format!("iso-8859-{number}")
    } else if let Some(number) = lower.strip_prefix("microsoft-cp") {
        format!("windows-{number}")
    } else if lower.starts_with("tis620") {
        "tis-620".to_string()
    } else {
        lower
    };
    encoding_rs::Encoding::for_label(label.as_bytes()).unwrap_or(encoding_rs::WINDOWS_1252)
}

fn decode(bytes: &[u8], encoding: &'static encoding_rs::Encoding) -> String {
    let bytes = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes);
    let (text, _) = encoding.decode_without_bom_handling(bytes);
    text.replace("\r\n", "\n").replace('\r', "\n")
}

/// The encoding an .aff file declares (UTF-8 when it starts with a byte-order mark).
fn declared_encoding(aff: &[u8]) -> &'static encoding_rs::Encoding {
    if aff.starts_with(b"\xef\xbb\xbf") {
        return encoding_rs::UTF_8;
    }
    for line in aff.split(|byte| *byte == b'\n') {
        let line = String::from_utf8_lossy(line);
        let mut words = line.split_whitespace();
        if words.next() == Some("SET") {
            if let Some(name) = words.next() {
                return encoding_for(name);
            }
        }
    }
    // Hunspell's default.
    encoding_rs::WINDOWS_1252
}

/// Numeric flags ("FLAG num") as numbers only: "17X" becomes "17", and the invalid
/// flag 0 becomes 65000.
fn clean_num_flags(flags: &str) -> String {
    flags
        .split(',')
        .filter_map(|piece| {
            let digits: String = piece
                .trim()
                .chars()
                .take_while(char::is_ascii_digit)
                .collect();
            match digits.parse::<u32>() {
                Ok(0) => Some("65000".to_string()),
                Ok(number) if number <= 65535 => Some(number.to_string()),
                _ => None,
            }
        })
        .collect::<Vec<_>>()
        .join(",")
}

/// The leading digits of a word ("2$" → 2), as Hunspell reads counts.
fn leading_number(word: &str) -> Option<usize> {
    let digits: String = word.chars().take_while(char::is_ascii_digit).collect();
    digits.parse().ok()
}

fn is_affix_header(words: &[&str]) -> bool {
    words.len() >= 4
        && matches!(words[0], "PFX" | "SFX")
        && matches!(words[2], "Y" | "N")
        && leading_number(words[3]).is_some()
        && (words.len() == 4 || words[4].starts_with('#'))
}

/// Rewrites an affix row's flag and continuation flags for numeric-flag dictionaries.
fn clean_affix_row(words: &[&str], numeric: bool) -> String {
    let mut out: Vec<String> = words.iter().map(|word| word.to_string()).collect();
    if out.len() >= 5 {
        out[4] = repair_condition(words[4]);
    }
    if !numeric || words.len() < 4 {
        return out.join(" ");
    }
    out[1] = clean_num_flags(words[1]);
    if let Some((add, flags)) = words[3].split_once('/') {
        let flags = clean_num_flags(flags);
        out[3] = if flags.is_empty() {
            add.to_string()
        } else {
            format!("{add}/{flags}")
        };
    }
    out.join(" ")
}

/// Mends bracket mistakes in an affix condition: a `]` whose `[` is missing (Bengali has
/// `^য়া]া` for `[^য়া]া`), a `[` never closed, and the empty `[]`.
fn repair_condition(condition: &str) -> String {
    let mut out: Vec<char> = Vec::with_capacity(condition.len() + 2);
    // Where the current group opened, and where the last group closed.
    let mut open: Option<usize> = None;
    let mut after_group = 0;
    for c in condition.chars() {
        match (c, open) {
            ('[', None) => {
                open = Some(out.len());
                out.push(c);
            }
            (']', Some(start)) => {
                if out.len() == start + 1 {
                    // `[]` matches nothing: any one character is the nearest sense.
                    out.truncate(start);
                    out.push('.');
                    after_group = out.len();
                } else {
                    out.push(c);
                    after_group = out.len();
                }
                open = None;
            }
            (']', None) => {
                if out.len() == after_group {
                    out.push('.');
                } else {
                    out.insert(after_group, '[');
                    out.push(']');
                }
                after_group = out.len();
            }
            _ => out.push(c),
        }
    }
    if let Some(start) = open {
        if out.len() == start + 1 {
            out.truncate(start);
            out.push('.');
        } else {
            out.push(']');
        }
    }
    out.into_iter().collect()
}

/// Directives whose argument is a flag.
const FLAG_DIRECTIVES: &[&str] = &[
    "COMPOUNDFLAG",
    "COMPOUNDBEGIN",
    "COMPOUNDMIDDLE",
    "COMPOUNDEND",
    "COMPOUNDPERMITFLAG",
    "COMPOUNDFORBIDFLAG",
    "ONLYINCOMPOUND",
    "NEEDAFFIX",
    "PSEUDOROOT",
    "CIRCUMFIX",
    "FORBIDDENWORD",
    "KEEPCASE",
    "NOSUGGEST",
    "NONGRAMSUGGEST",
    "SUBSTANDARD",
    "LEMMA_PRESENT",
    "WARN",
    "FORCEUCASE",
];

/// Turns an .aff/.dic pair as published into UTF-8 text that loads cleanly.
pub fn normalize(aff: &[u8], dic: &[u8]) -> Result<(String, String), String> {
    let encoding = declared_encoding(aff);
    let aff = decode(aff, encoding);
    let dic = decode(dic, encoding);
    let numeric = aff.lines().any(|line| {
        let mut words = line.split_whitespace();
        words.next() == Some("FLAG") && words.next() == Some("num")
    });

    let lines: Vec<&str> = aff.lines().collect();
    let mut out: Vec<String> = Vec::with_capacity(lines.len());
    let mut index = 0;
    while index < lines.len() {
        let line = lines[index];
        let words: Vec<&str> = line.split_whitespace().collect();
        if words.first() == Some(&"SET") {
            out.push("SET UTF-8".into());
            index += 1;
            continue;
        }
        if numeric && words.len() >= 2 && FLAG_DIRECTIVES.contains(&words[0]) {
            out.push(format!("{} {}", words[0], clean_num_flags(words[1])));
            index += 1;
            continue;
        }
        if is_affix_header(&words) {
            let (kind, flag) = (words[0], words[1]);
            let mut rows = Vec::new();
            let mut next = index + 1;
            while next < lines.len() {
                let row: Vec<&str> = lines[next].split_whitespace().collect();
                if row.len() >= 4 && row[0] == kind && row[1] == flag && !is_affix_header(&row) {
                    rows.push(clean_affix_row(&row, numeric));
                    next += 1;
                } else if row.is_empty() || row[0].starts_with('#') {
                    // A gap inside a block continues it only when the block goes on after it.
                    let resumes = lines[next + 1..]
                        .iter()
                        .map(|later| later.split_whitespace().collect::<Vec<_>>())
                        .find(|later| !later.is_empty() && !later[0].starts_with('#'))
                        .is_some_and(|later| {
                            later.len() >= 4
                                && later[0] == kind
                                && later[1] == flag
                                && !is_affix_header(&later)
                        });
                    if !resumes {
                        break;
                    }
                    next += 1;
                } else {
                    break;
                }
            }
            let flag = if numeric {
                clean_num_flags(flag)
            } else {
                flag.to_string()
            };
            out.push(format!("{kind} {flag} {} {}", words[2], rows.len()));
            out.extend(rows);
            index = next;
            continue;
        }
        out.push(line.to_string());
        index += 1;
    }
    let mut aff = out.join("\n");
    aff.push('\n');

    let dic = if numeric {
        let mut cleaned = String::with_capacity(dic.len());
        for (number, line) in dic.lines().enumerate() {
            if number > 0 {
                if let Some(slash) = flag_slash(line) {
                    let (word, rest) = line.split_at(slash);
                    let rest = &rest[1..];
                    let end = rest.find(|c: char| c.is_whitespace()).unwrap_or(rest.len());
                    let flags = clean_num_flags(&rest[..end]);
                    cleaned.push_str(word);
                    if !flags.is_empty() {
                        cleaned.push('/');
                        cleaned.push_str(&flags);
                    }
                    cleaned.push_str(&rest[end..]);
                    cleaned.push('\n');
                    continue;
                }
            }
            cleaned.push_str(line);
            cleaned.push('\n');
        }
        cleaned
    } else {
        dic
    };
    Ok((aff, dic))
}

/// The byte offset of the slash that starts a .dic line's flags (not an escaped "\/").
fn flag_slash(line: &str) -> Option<usize> {
    let bytes = line.as_bytes();
    (1..bytes.len()).find(|&i| bytes[i] == b'/' && bytes[i - 1] != b'\\')
}

/// Loads a cleaned-up pair once, to refuse a dictionary that does not load.
pub fn validate(aff: &str, dic: &str) -> Result<(), String> {
    spellbook::Dictionary::new(aff, dic)
        .map(|_| ())
        .map_err(|error| format!("The dictionary does not load: {error}"))
}

// --------------------------------------------------------------- scripts --

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Script {
    Latin,
    Devanagari,
    Bengali,
    Gujarati,
    Tamil,
    Telugu,
    Kannada,
    Sinhala,
    Arabic,
    Hebrew,
    Greek,
    Cyrillic,
    Hangul,
}

fn script_of(c: char) -> Option<Script> {
    let code = c as u32;
    Some(match code {
        0x41..=0x5a | 0x61..=0x7a | 0xc0..=0x24f | 0x1e00..=0x1eff => Script::Latin,
        0x900..=0x97f | 0xa8e0..=0xa8ff => Script::Devanagari,
        0x980..=0x9ff => Script::Bengali,
        0xa80..=0xaff => Script::Gujarati,
        0xb80..=0xbff => Script::Tamil,
        0xc00..=0xc7f => Script::Telugu,
        0xc80..=0xcff => Script::Kannada,
        0xd80..=0xdff => Script::Sinhala,
        0x600..=0x6ff | 0x750..=0x77f | 0xfb50..=0xfdff | 0xfe70..=0xfeff => Script::Arabic,
        0x590..=0x5ff | 0xfb1d..=0xfb4f => Script::Hebrew,
        0x370..=0x3ff | 0x1f00..=0x1fff => Script::Greek,
        0x400..=0x52f => Script::Cyrillic,
        0xac00..=0xd7af | 0x1100..=0x11ff | 0x3130..=0x318f => Script::Hangul,
        _ => return None,
    })
}

/// The script a dictionary checks (words in other scripts are left alone).
fn dictionary_script(id: &str) -> Script {
    match id.trim_start_matches("spell-") {
        "hi" | "mr" | "ne" | "sa" => Script::Devanagari,
        "bn" | "as" => Script::Bengali,
        "gu" => Script::Gujarati,
        "ta" => Script::Tamil,
        "te" => Script::Telugu,
        "kn" => Script::Kannada,
        "si" => Script::Sinhala,
        "ar" | "fa" => Script::Arabic,
        "he" => Script::Hebrew,
        "el" => Script::Greek,
        "ru" | "uk" | "be" | "bg" | "sr" => Script::Cyrillic,
        "ko" => Script::Hangul,
        _ => Script::Latin,
    }
}

/// The dictionary for a language of the app ("en" is the spelling chosen in
/// Preferences, "pt" the installed variety), or None when there is none.
pub fn dictionary_for(
    language: &str,
    english: &str,
    installed: &dyn Fn(&str) -> bool,
) -> Option<String> {
    let candidates: Vec<String> = match language {
        "en" => vec![format!("spell-{english}")],
        "en-GB" | "en-US" => vec![format!("spell-{language}")],
        "pt" => vec!["spell-pt-PT".into(), "spell-pt-BR".into()],
        "zh" | "zh-hant" | "ja" => Vec::new(),
        other => vec![format!("spell-{other}")],
    };
    let known: Vec<String> = candidates
        .into_iter()
        .filter(|id| models::find(id).is_some())
        .collect();
    known
        .iter()
        .find(|id| installed(id))
        .or(known.first())
        .cloned()
}

// --------------------------------------------------------------- words --

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Misspelling {
    /// UTF-16 offsets into the checked text.
    pub start: usize,
    pub end: usize,
    pub word: String,
}

/// Byte ranges of links and e-mail addresses (whitespace-separated chunks).
fn skipped_ranges(text: &str) -> Vec<(usize, usize)> {
    let mut ranges = Vec::new();
    let mut start = None;
    for (index, c) in text
        .char_indices()
        .chain(std::iter::once((text.len(), ' ')))
    {
        if c.is_whitespace() {
            if let Some(from) = start.take() {
                let chunk: &str = &text[from..index];
                let lower = chunk.to_ascii_lowercase();
                if lower.contains("://")
                    || lower.starts_with("www.")
                    || (chunk.contains('@') && chunk.contains('.'))
                {
                    ranges.push((from, index));
                }
            }
        } else if start.is_none() {
            start = Some(index);
        }
    }
    ranges
}

/// The words worth checking with a dictionary for `script`: (byte start, byte end, word).
fn words_to_check(text: &str, script: Script) -> Vec<(usize, usize, &str)> {
    let skipped = skipped_ranges(text);
    let mut out = Vec::new();
    for (start, word) in text.split_word_bound_indices() {
        let end = start + word.len();
        let Some(first) = word.chars().find(|c| c.is_alphabetic()) else {
            continue;
        };
        if script_of(first) != Some(script) {
            continue;
        }
        if word.chars().any(char::is_numeric) {
            continue;
        }
        if skipped.iter().any(|&(from, to)| start >= from && end <= to) {
            continue;
        }
        // Acronyms such as VITM or NCSM.
        let letters: Vec<char> = word.chars().filter(|c| c.is_alphabetic()).collect();
        if letters.len() >= 2 && letters.iter().all(|c| c.is_uppercase()) {
            continue;
        }
        let word = word.trim_matches(|c: char| c == '\'' || c == '’');
        if word.is_empty() {
            continue;
        }
        out.push((start, end, word));
    }
    out
}

/// UTF-16 offsets for byte offsets that only increase.
struct Utf16Cursor<'a> {
    text: &'a str,
    byte: usize,
    unit: usize,
}

impl<'a> Utf16Cursor<'a> {
    fn new(text: &'a str) -> Self {
        Utf16Cursor {
            text,
            byte: 0,
            unit: 0,
        }
    }

    fn at(&mut self, byte: usize) -> usize {
        if byte > self.byte {
            self.unit += self.text[self.byte..byte]
                .chars()
                .map(char::len_utf16)
                .sum::<usize>();
            self.byte = byte;
        }
        self.unit
    }
}

// ------------------------------------------------------------- checker --

struct Loaded {
    dictionary: spellbook::Dictionary,
    script: Script,
    cache: Mutex<HashMap<String, bool>>,
}

impl Loaded {
    fn knows(&self, word: &str) -> bool {
        if let Some(known) = self.cache.lock().expect("spelling cache").get(word) {
            return *known;
        }
        let known = self.dictionary.check(word);
        let mut cache = self.cache.lock().expect("spelling cache");
        if cache.len() >= CACHE_LIMIT {
            cache.clear();
        }
        cache.insert(word.to_string(), known);
        known
    }
}

type Slot = Arc<OnceLock<Result<Arc<Loaded>, String>>>;

/// Loaded dictionaries and the words you added, shared by the window's commands.
#[derive(Default)]
pub struct Speller {
    loaded: Mutex<HashMap<PathBuf, Slot>>,
    personal: Mutex<HashMap<String, HashSet<String>>>,
}

impl Speller {
    /// Forgets loaded dictionaries (after an install, a removal or a new folder).
    pub fn reload(&self) {
        self.loaded.lock().expect("dictionaries").clear();
    }

    fn dictionary(&self, models: &Path, id: &str) -> Result<Arc<Loaded>, String> {
        let item = models::find(id).ok_or_else(|| format!("No dictionary {id}."))?;
        let store = Store::new(models.to_path_buf());
        if !store.is_installed(item) {
            return Err(format!(
                "The {} dictionary is not installed: download it in Setup → Spelling and grammar.",
                item.name
            ));
        }
        let folder = store.folder(item);
        let slot = self
            .loaded
            .lock()
            .expect("dictionaries")
            .entry(folder.clone())
            .or_default()
            .clone();
        slot.get_or_init(|| {
            let read = |name: &str| {
                fs::read_to_string(folder.join(name))
                    .map_err(|error| format!("Cannot read the {} dictionary: {error}", item.name))
            };
            let dictionary = spellbook::Dictionary::new(&read(SPELLING_AFF)?, &read(SPELLING_DIC)?)
                .map_err(|error| format!("The {} dictionary does not load: {error}", item.name))?;
            Ok(Arc::new(Loaded {
                dictionary,
                script: dictionary_script(id),
                cache: Mutex::new(HashMap::new()),
            }))
        })
        .clone()
    }

    pub fn personal_words(&self, data: &Path, id: &str) -> HashSet<String> {
        let mut personal = self.personal.lock().expect("personal words");
        personal
            .entry(id.to_string())
            .or_insert_with(|| {
                fs::read_to_string(personal_file(data, id))
                    .map(|text| {
                        text.lines()
                            .map(str::trim)
                            .filter(|word| !word.is_empty())
                            .map(String::from)
                            .collect()
                    })
                    .unwrap_or_default()
            })
            .clone()
    }

    /// The misspelled words of `text`.
    pub fn check(
        &self,
        models: &Path,
        data: &Path,
        id: &str,
        text: &str,
    ) -> Result<Vec<Misspelling>, String> {
        if text.len() > MAX_TEXT {
            return Err("The text is too long to check at once.".into());
        }
        let loaded = self.dictionary(models, id)?;
        let personal = self.personal_words(data, id);
        let mut cursor = Utf16Cursor::new(text);
        let mut out = Vec::new();
        for (start, end, word) in words_to_check(text, loaded.script) {
            if personal.contains(word) || personal.contains(&word.to_lowercase()) {
                continue;
            }
            if !loaded.knows(word) {
                // The trimmed word sits inside [start, end); find where.
                let offset = text[start..end].find(word).unwrap_or(0);
                let from = cursor.at(start + offset);
                let to = cursor.at(start + offset + word.len());
                out.push(Misspelling {
                    start: from,
                    end: to,
                    word: word.to_string(),
                });
            }
        }
        Ok(out)
    }

    pub fn suggest(&self, models: &Path, id: &str, word: &str) -> Result<Vec<String>, String> {
        let loaded = self.dictionary(models, id)?;
        let mut suggestions = Vec::new();
        loaded.dictionary.suggest(word, &mut suggestions);
        suggestions.truncate(MAX_SUGGESTIONS);
        Ok(suggestions)
    }

    /// Adds a word to your own list for this dictionary.
    pub fn add(&self, data: &Path, id: &str, word: &str) -> Result<(), String> {
        let word = word.trim();
        if word.is_empty() || word.contains(char::is_whitespace) || word.len() > 200 {
            return Err("Only single words can be added.".into());
        }
        let mut words = self.personal_words(data, id);
        if !words.insert(word.to_string()) {
            return Ok(());
        }
        let mut sorted: Vec<&String> = words.iter().collect();
        sorted.sort();
        let text: String = sorted.iter().map(|word| format!("{word}\n")).collect();
        let path = personal_file(data, id);
        crate::store::atomic_write(&path, text.as_bytes(), true, true)
            .map_err(|error| error.to_string())?;
        self.personal
            .lock()
            .expect("personal words")
            .insert(id.to_string(), words);
        Ok(())
    }
}

fn personal_file(data: &Path, id: &str) -> PathBuf {
    data.join("spelling").join(format!("{id}.txt"))
}

#[cfg(test)]
mod tests {
    use super::*;

    const AFF: &str = "SET UTF-8\nTRY abc\n\nSFX S Y 1\nSFX S 0 s .\nSFX S 0 es [sxz]\n";

    #[test]
    fn affix_blocks_get_their_real_row_count() {
        let (aff, dic) = normalize(AFF.as_bytes(), b"2\ncat/S\nbox/S\n").unwrap();
        assert!(aff.contains("SFX S Y 2\n"), "{aff}");
        let dictionary = spellbook::Dictionary::new(&aff, &dic).unwrap();
        assert!(dictionary.check("cats"));
        assert!(dictionary.check("boxes"));
        assert!(!dictionary.check("catz"));
    }

    #[test]
    fn counts_with_stray_characters_and_byte_order_marks_load() {
        let aff = "\u{feff}SET UTF-8\r\nSFX X Y 1$\r\nSFX X 0 s .\r\n";
        let (aff, dic) = normalize(aff.as_bytes(), "\u{feff}1\r\nword/X\r\n".as_bytes()).unwrap();
        assert!(aff.starts_with("SET UTF-8\n"));
        assert!(aff.contains("SFX X Y 1\n"));
        assert!(spellbook::Dictionary::new(&aff, &dic)
            .unwrap()
            .check("words"));
    }

    #[test]
    fn legacy_encodings_become_utf8() {
        // "λόγος" in ISO 8859-7.
        let dic = [b"1\n".as_slice(), &[0xeb, 0xfc, 0xe3, 0xef, 0xf2, b'\n']].concat();
        let (aff, dic) = normalize(b"SET ISO8859-7\nTRY a\n", &dic).unwrap();
        assert!(aff.starts_with("SET UTF-8"));
        assert!(dic.contains("λόγος"));
        assert!(spellbook::Dictionary::new(&aff, &dic)
            .unwrap()
            .check("λόγος"));
    }

    #[test]
    fn broken_conditions_are_mended() {
        assert_eq!(repair_condition("^য়া]া"), "[^য়া]া");
        assert_eq!(repair_condition("[ab]c]d"), "[ab][c]d");
        assert_eq!(repair_condition("[]a"), ".a");
        assert_eq!(repair_condition("a[bc"), "a[bc]");
        assert_eq!(repair_condition("a["), "a.");
        assert_eq!(repair_condition("]"), ".");
        assert_eq!(repair_condition("[^aeiou]y"), "[^aeiou]y");
        assert_eq!(repair_condition("."), ".");
        let aff = "SET UTF-8\nSFX v Y 1\nSFX v া ব ^য়া]া\n";
        let (aff, dic) = normalize(aff.as_bytes(), "1\nজানা/v\n".as_bytes()).unwrap();
        assert!(aff.contains("SFX v া ব [^য়া]া"));
        validate(&aff, &dic).unwrap();
    }

    #[test]
    fn numeric_flags_are_made_valid() {
        let aff = "SET UTF-8\nFLAG num\nSFX 0 N 1\nSFX 0 0 ler .\nSFX 17 Y 1\nSFX 17 0 s/0,9X .\n";
        let (aff, dic) = normalize(aff.as_bytes(), b"2\nev/0\nkitap/17X\n").unwrap();
        assert!(aff.contains("SFX 65000 N 1"), "{aff}");
        assert!(aff.contains("SFX 17 0 s/65000,9 ."), "{aff}");
        assert!(dic.contains("kitap/17\n"));
        let dictionary = spellbook::Dictionary::new(&aff, &dic).unwrap();
        assert!(dictionary.check("evler"));
        assert!(dictionary.check("kitaps"));
    }

    #[test]
    fn words_in_other_scripts_links_numbers_and_acronyms_are_left_alone() {
        let text = "मेरा VITM नाम Bengaluru 2026 www.example.org a@b.in ठीक";
        let words: Vec<&str> = words_to_check(text, Script::Devanagari)
            .into_iter()
            .map(|(_, _, word)| word)
            .collect();
        assert_eq!(words, ["मेरा", "नाम", "ठीक"]);
        let latin: Vec<&str> = words_to_check(
            "Don't check NCSM or http://x.y/z, check recieve.",
            Script::Latin,
        )
        .into_iter()
        .map(|(_, _, word)| word)
        .collect();
        assert_eq!(latin, ["Don't", "check", "or", "check", "recieve"]);
    }

    #[test]
    fn utf16_offsets_count_surrogate_pairs() {
        let text = "😀 ab";
        let mut cursor = Utf16Cursor::new(text);
        assert_eq!(cursor.at(text.find('a').unwrap()), 3);
    }

    #[test]
    fn english_follows_the_chosen_spelling() {
        let none = |_: &str| false;
        assert_eq!(
            dictionary_for("en", "en-GB", &none).as_deref(),
            Some("spell-en-GB")
        );
        assert_eq!(
            dictionary_for("en", "en-US", &none).as_deref(),
            Some("spell-en-US")
        );
        // The chosen spelling, even when only the other one is installed.
        let only_us = |id: &str| id == "spell-en-US";
        assert_eq!(
            dictionary_for("en", "en-GB", &only_us).as_deref(),
            Some("spell-en-GB")
        );
        // Portuguese takes whichever variety is installed.
        let only_brazil = |id: &str| id == "spell-pt-BR";
        assert_eq!(
            dictionary_for("pt", "en-GB", &only_brazil).as_deref(),
            Some("spell-pt-BR")
        );
        assert_eq!(
            dictionary_for("hi", "en-GB", &none).as_deref(),
            Some("spell-hi")
        );
        assert_eq!(dictionary_for("ml", "en-GB", &none), None);
        assert_eq!(dictionary_for("zh", "en-GB", &none), None);
    }
}
