//! Pinyin to Chinese characters, offline, from the Rime project's dictionaries.
//!
//! [`compile_simplified`] and [`compile_traditional`] turn the Rime dictionary files
//! (downloaded once by the app) into a compact table. [`Dictionary::from_bytes`]
//! loads one, and [`Dictionary::convert`] reads a run of Pinyin letters: it splits the
//! run into syllables and words together and keeps the most likely sentence under a
//! word-frequency model, the way Rime builds a sentence without its grammar plug-in.
//! [`Dictionary::candidates`] gives the best few sentences for the alternatives bar.
//!
//! Simplified characters come from Rime's `pinyin_simp` (words and frequencies from
//! Android's open-source Pinyin IME); traditional ones from `luna_pinyin` with the
//! word frequencies of `rime-essay`, as Rime's own Luna Pinyin uses them.

use std::collections::{BTreeMap, HashMap, HashSet};

const MAGIC: &[u8; 4] = b"UTPY";
const FORMAT: u8 = 1;
/// The longest word, in syllables, looked up.
const MAX_WORD_SYLLABLES: usize = 8;
/// The longest Pinyin syllable ("zhuang", "shuang").
const MAX_SYLLABLE: usize = 6;
/// Readings of a character used to spell a word (Rime's threshold for word making).
const MIN_READING_SHARE: f64 = 0.05;
/// Extra cost per word, so that one known word beats the same characters spelt alone.
const WORD_PENALTY: f32 = 1.5;
/// Cost of a letter that no syllable covers (kept as typed).
const LETTER_COST: f32 = 30.0;
/// How many sentences each position keeps while searching.
const BEAM: usize = 10;

#[derive(Clone, Copy)]
struct Entry {
    code: (u32, u16),
    text: (u32, u16),
    cost: f32,
}

/// A loaded table: words by their syllables, cheapest first.
pub struct Dictionary {
    arena: String,
    entries: Vec<Entry>,
    syllables: HashSet<String>,
}

/// One word read from a Rime dictionary file.
struct Raw {
    text: String,
    code: Vec<String>,
    weight: f64,
}

/// Rime writes ü as "v"; the Android data writes "lue"/"nue" where Luna writes "lve"/"nve".
fn canonical_syllable(syllable: &str) -> String {
    let lower = syllable.trim().to_ascii_lowercase().replace('ü', "v");
    match lower.as_str() {
        "lue" => "lve".into(),
        "nue" => "nve".into(),
        _ => lower,
    }
}

/// Entries of a `.dict.yaml`: text, code (syllables) and optional weight ("12", "1.5" or "98%").
/// Words reachable from a position: the end position and the words with their costs.
type Edge = (usize, Vec<(String, f32)>);

/// A dictionary line: the text, its syllables and its weight (when given).
type DictLine = (String, Vec<String>, Option<String>);

fn parse_rime_dict(yaml: &str) -> Result<Vec<DictLine>, String> {
    let mut lines = yaml.lines();
    // The body starts after the YAML header, which ends with "...".
    if !lines.by_ref().any(|line| line.trim_end() == "...") {
        return Err("This is not a Rime dictionary (no header end).".into());
    }
    let mut entries = Vec::new();
    for line in lines {
        if line.starts_with('#') || line.trim().is_empty() {
            continue;
        }
        let mut fields = line.split('\t');
        let (Some(text), Some(code)) = (fields.next(), fields.next()) else {
            continue;
        };
        if text.is_empty() || code.trim().is_empty() {
            continue;
        }
        let code: Vec<String> = code.split_whitespace().map(canonical_syllable).collect();
        if code.is_empty()
            || code
                .iter()
                .any(|s| !s.bytes().all(|b| b.is_ascii_lowercase()))
        {
            continue;
        }
        let weight = fields
            .next()
            .map(|w| w.trim().to_string())
            .filter(|w| !w.is_empty());
        entries.push((text.to_string(), code, weight));
    }
    if entries.is_empty() {
        return Err("The Rime dictionary has no entries.".into());
    }
    Ok(entries)
}

fn number(weight: &str) -> Option<f64> {
    weight
        .trim_end_matches('%')
        .parse::<f64>()
        .ok()
        .filter(|w| w.is_finite() && *w >= 0.0)
}

/// Simplified characters: Rime's `pinyin_simp.dict.yaml`, which carries its own frequencies.
pub fn compile_simplified(pinyin_simp: &str) -> Result<Vec<u8>, String> {
    let raw = parse_rime_dict(pinyin_simp)?
        .into_iter()
        .map(|(text, code, weight)| Raw {
            weight: weight.as_deref().and_then(number).unwrap_or(0.0).max(0.5),
            text,
            code,
        })
        .collect();
    Ok(serialize(raw))
}

/// Traditional characters: Rime's `luna_pinyin.dict.yaml` with the word frequencies of
/// `essay.txt`. Words in the essay that the dictionary does not list are spelt from the
/// readings of their characters, as Rime's "preset vocabulary" does.
pub fn compile_traditional(luna_pinyin: &str, essay: &str) -> Result<Vec<u8>, String> {
    let mut frequency: HashMap<&str, f64> = HashMap::new();
    for line in essay.lines() {
        let mut fields = line.split('\t');
        if let (Some(word), Some(count)) = (fields.next(), fields.next()) {
            if let Some(count) = number(count) {
                frequency.insert(word, count);
            }
        }
    }
    if frequency.is_empty() {
        return Err("The Rime essay has no words.".into());
    }
    let entries = parse_rime_dict(luna_pinyin)?;
    // Readings of single characters, with their shares.
    let mut readings: HashMap<char, Vec<(String, f64)>> = HashMap::new();
    let mut listed: HashSet<&str> = HashSet::new();
    let mut raw = Vec::new();
    for (text, code, weight) in &entries {
        let mut chars = text.chars();
        let single = chars.next().filter(|_| chars.next().is_none());
        if let Some(ch) = single {
            let share = match weight.as_deref() {
                Some(w) if w.ends_with('%') => number(w).unwrap_or(100.0) / 100.0,
                _ => 1.0,
            };
            readings
                .entry(ch)
                .or_default()
                .push((code[0].clone(), share));
        } else {
            listed.insert(text.as_str());
            let essay = frequency.get(text.as_str()).copied().unwrap_or(0.0);
            let given = weight
                .as_deref()
                .filter(|w| !w.ends_with('%'))
                .and_then(number);
            raw.push(Raw {
                text: text.clone(),
                code: code.clone(),
                weight: given.unwrap_or(essay).max(0.5),
            });
        }
    }
    for list in readings.values_mut() {
        let total: f64 = list.iter().map(|(_, share)| share).sum();
        if total > 0.0 {
            for (_, share) in list.iter_mut() {
                *share /= total;
            }
        }
    }
    for (&ch, list) in &readings {
        let mut buffer = [0u8; 4];
        let text: &str = ch.encode_utf8(&mut buffer);
        let count = frequency.get(text).copied().unwrap_or(1.0);
        for (syllable, share) in list {
            if *share > 0.0 {
                raw.push(Raw {
                    text: text.to_string(),
                    code: vec![syllable.clone()],
                    weight: (count * share).max(0.5),
                });
            }
        }
    }
    // The essay's words that the dictionary does not spell.
    for (&word, &count) in &frequency {
        let length = word.chars().count();
        if !(2..=MAX_WORD_SYLLABLES).contains(&length) || listed.contains(word) {
            continue;
        }
        let mut spellings: Vec<(Vec<String>, f64)> = vec![(Vec::new(), 1.0)];
        let mut ok = true;
        for ch in word.chars() {
            let Some(options) = readings.get(&ch) else {
                ok = false;
                break;
            };
            let usable: Vec<&(String, f64)> = options
                .iter()
                .filter(|(_, s)| *s >= MIN_READING_SHARE)
                .collect();
            if usable.is_empty() {
                ok = false;
                break;
            }
            let mut next = Vec::with_capacity(spellings.len() * usable.len());
            for (code, share) in &spellings {
                for (syllable, part) in &usable {
                    let mut code = code.clone();
                    code.push(syllable.clone());
                    next.push((code, share * part));
                }
            }
            // Keep the likeliest four spellings of a word.
            next.sort_by(|a, b| b.1.total_cmp(&a.1));
            next.truncate(4);
            spellings = next;
        }
        if !ok {
            continue;
        }
        for (code, share) in spellings {
            raw.push(Raw {
                text: word.to_string(),
                code,
                weight: (count * share).max(0.5),
            });
        }
    }
    Ok(serialize(raw))
}

/// Writes the table: entries sorted by code, each with a cost of `-ln(p)`.
fn serialize(raw: Vec<Raw>) -> Vec<u8> {
    let total: f64 = raw.iter().map(|r| r.weight).sum::<f64>().max(1.0);
    // Merge duplicates (the same text under the same code), keeping the larger weight.
    let mut merged: BTreeMap<(String, String), f64> = BTreeMap::new();
    for item in raw {
        let key = (item.code.join(" "), item.text);
        let weight = merged.entry(key).or_insert(0.0);
        if item.weight > *weight {
            *weight = item.weight;
        }
    }
    let mut by_code: BTreeMap<String, Vec<(String, f32)>> = BTreeMap::new();
    for ((code, text), weight) in merged {
        let cost = (total.ln() - weight.ln()) as f32;
        by_code.entry(code).or_default().push((text, cost));
    }
    let mut arena = String::new();
    let mut strings: HashMap<String, (u32, u16)> = HashMap::new();
    let mut intern = |value: &str, arena: &mut String| -> (u32, u16) {
        if let Some(&slot) = strings.get(value) {
            return slot;
        }
        let slot = (arena.len() as u32, value.len() as u16);
        arena.push_str(value);
        strings.insert(value.to_string(), slot);
        slot
    };
    let mut entries: Vec<Entry> = Vec::new();
    for (code, mut words) in by_code {
        words.sort_by(|a, b| a.1.total_cmp(&b.1));
        // At most 40 words per spelling: the alternatives bar shows nine.
        words.truncate(40);
        let code_slot = intern(&code, &mut arena);
        for (text, cost) in words {
            let text_slot = intern(&text, &mut arena);
            entries.push(Entry {
                code: code_slot,
                text: text_slot,
                cost,
            });
        }
    }
    let mut out = Vec::with_capacity(16 + entries.len() * 16 + arena.len());
    out.extend_from_slice(MAGIC);
    out.push(FORMAT);
    out.extend_from_slice(&(entries.len() as u32).to_le_bytes());
    out.extend_from_slice(&(arena.len() as u32).to_le_bytes());
    for entry in &entries {
        out.extend_from_slice(&entry.code.0.to_le_bytes());
        out.extend_from_slice(&entry.code.1.to_le_bytes());
        out.extend_from_slice(&entry.text.0.to_le_bytes());
        out.extend_from_slice(&entry.text.1.to_le_bytes());
        out.extend_from_slice(&entry.cost.to_le_bytes());
    }
    out.extend_from_slice(arena.as_bytes());
    out
}

/// A partial sentence: its cost and its text.
#[derive(Clone)]
struct Path {
    cost: f32,
    text: String,
}

impl Dictionary {
    /// Loads a table written by `compile_simplified` or `compile_traditional`.
    pub fn from_bytes(bytes: &[u8]) -> Result<Dictionary, String> {
        let damaged = || "The Chinese dictionary is damaged; install it again.".to_string();
        if bytes.len() < 13 || &bytes[..4] != MAGIC {
            return Err(damaged());
        }
        if bytes[4] != FORMAT {
            return Err("The Chinese dictionary is from another version; install it again.".into());
        }
        let u32_at = |at: usize| {
            u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]])
        };
        let count = u32_at(5) as usize;
        let arena_len = u32_at(9) as usize;
        let table = 13;
        let arena_at = table + count.checked_mul(16).ok_or_else(damaged)?;
        if bytes.len() != arena_at + arena_len {
            return Err(damaged());
        }
        let arena = std::str::from_utf8(&bytes[arena_at..])
            .map_err(|_| damaged())?
            .to_string();
        let mut entries = Vec::with_capacity(count);
        for index in 0..count {
            let at = table + index * 16;
            let entry = Entry {
                code: (
                    u32_at(at),
                    u16::from_le_bytes([bytes[at + 4], bytes[at + 5]]),
                ),
                text: (
                    u32_at(at + 6),
                    u16::from_le_bytes([bytes[at + 10], bytes[at + 11]]),
                ),
                cost: f32::from_le_bytes([
                    bytes[at + 12],
                    bytes[at + 13],
                    bytes[at + 14],
                    bytes[at + 15],
                ]),
            };
            for (start, len) in [entry.code, entry.text] {
                let end = start as usize + len as usize;
                if end > arena.len()
                    || !arena.is_char_boundary(start as usize)
                    || !arena.is_char_boundary(end)
                {
                    return Err(damaged());
                }
            }
            entries.push(entry);
        }
        let mut dictionary = Dictionary {
            arena,
            entries,
            syllables: HashSet::new(),
        };
        let mut syllables = HashSet::new();
        for entry in &dictionary.entries {
            for syllable in dictionary.str(entry.code).split(' ') {
                if !syllables.contains(syllable) {
                    syllables.insert(syllable.to_string());
                }
            }
        }
        dictionary.syllables = syllables;
        Ok(dictionary)
    }

    fn str(&self, (start, len): (u32, u16)) -> &str {
        &self.arena[start as usize..start as usize + len as usize]
    }

    /// The first entry whose code is not less than `key`.
    fn lower_bound(&self, key: &str) -> usize {
        self.entries
            .partition_point(|entry| self.str(entry.code) < key)
    }

    /// Words spelt exactly `code`, cheapest first.
    fn words<'a>(&'a self, code: &'a str) -> impl Iterator<Item = (&'a str, f32)> + 'a {
        let start = self.lower_bound(code);
        self.entries[start..]
            .iter()
            .take_while(move |entry| self.str(entry.code) == code)
            .map(|entry| (self.str(entry.text), entry.cost))
    }

    /// Whether some word's spelling starts with `prefix` followed by another syllable.
    fn continues(&self, prefix: &str) -> bool {
        let probe = format!("{prefix} ");
        self.entries
            .get(self.lower_bound(&probe))
            .is_some_and(|entry| self.str(entry.code).starts_with(&probe))
    }

    /// Words in the table (for tests and diagnostics).
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// The most likely characters for a run of Pinyin letters ("nihao", "xi'an").
    /// Letters that no syllable explains are kept as typed.
    pub fn convert(&self, input: &str) -> String {
        self.candidates(input, 1)
            .into_iter()
            .next()
            .unwrap_or_default()
    }

    /// The best `limit` distinct sentences for a run of Pinyin letters.
    pub fn candidates(&self, input: &str, limit: usize) -> Vec<String> {
        let letters: Vec<u8> = input
            .chars()
            .filter_map(|ch| match ch {
                'ü' | 'Ü' => Some(b'v'),
                ' ' | '\t' | '\'' | '’' => Some(b'\''),
                ch if ch.is_ascii_alphabetic() => Some(ch.to_ascii_lowercase() as u8),
                _ => None,
            })
            .collect();
        // Positions of the letters, and where each run between apostrophes ends.
        let mut text: Vec<u8> = Vec::new();
        let mut hard_break: Vec<bool> = vec![true];
        for &byte in &letters {
            if byte == b'\'' {
                if let Some(last) = hard_break.last_mut() {
                    *last = true;
                }
            } else {
                text.push(byte);
                hard_break.push(false);
            }
        }
        if let Some(last) = hard_break.last_mut() {
            *last = true;
        }
        let n = text.len();
        if n == 0 {
            return Vec::new();
        }
        // Syllables starting at each position: (end, canonical syllable).
        let mut syllables_at: Vec<Vec<(usize, String)>> = vec![Vec::new(); n];
        for (start, list) in syllables_at.iter_mut().enumerate() {
            for end in start + 1..=(start + MAX_SYLLABLE).min(n) {
                if hard_break[start + 1..end].iter().any(|b| *b) {
                    break;
                }
                let piece = std::str::from_utf8(&text[start..end]).unwrap_or_default();
                let canonical = canonical_syllable(piece);
                if self.syllables.contains(&canonical) {
                    list.push((end, canonical));
                }
            }
        }
        // Words: walk syllable chains from each position while some spelling continues.
        // For each start position: (end position, the words spelled between them and their costs).
        let mut edges: Vec<Vec<Edge>> = vec![Vec::new(); n];
        for start in 0..n {
            let mut stack: Vec<(usize, String, usize)> = syllables_at[start]
                .iter()
                .map(|(end, syllable)| (*end, syllable.clone(), 1))
                .collect();
            while let Some((end, code, count)) = stack.pop() {
                let words: Vec<(String, f32)> = self
                    .words(&code)
                    .take(BEAM)
                    .map(|(text, cost)| (text.to_string(), cost + WORD_PENALTY))
                    .collect();
                if !words.is_empty() {
                    edges[start].push((end, words));
                }
                if count < MAX_WORD_SYLLABLES && end < n && self.continues(&code) {
                    for (next_end, syllable) in &syllables_at[end] {
                        stack.push((*next_end, format!("{code} {syllable}"), count + 1));
                    }
                }
            }
            // A letter nothing explains stays as typed.
            edges[start].push((
                start + 1,
                vec![((text[start] as char).to_string(), LETTER_COST)],
            ));
        }
        // Keep the `BEAM` best distinct sentences ending at each position.
        let mut best: Vec<Vec<Path>> = vec![Vec::new(); n + 1];
        best[0].push(Path {
            cost: 0.0,
            text: String::new(),
        });
        for start in 0..n {
            if best[start].is_empty() {
                continue;
            }
            let here = std::mem::take(&mut best[start]);
            for (end, words) in &edges[start] {
                for path in &here {
                    for (word, cost) in words {
                        let candidate = Path {
                            cost: path.cost + cost,
                            text: format!("{}{}", path.text, word),
                        };
                        insert(&mut best[*end], candidate);
                    }
                }
            }
            best[start] = here;
        }
        let mut done = std::mem::take(&mut best[n]);
        done.sort_by(|a, b| a.cost.total_cmp(&b.cost));
        done.into_iter()
            .take(limit.max(1))
            .map(|path| path.text)
            .collect()
    }
}

/// Adds a sentence to a position's list, keeping it short, sorted-ish and distinct.
fn insert(list: &mut Vec<Path>, candidate: Path) {
    if let Some(existing) = list.iter_mut().find(|path| path.text == candidate.text) {
        if candidate.cost < existing.cost {
            existing.cost = candidate.cost;
        }
        return;
    }
    if list.len() < BEAM {
        list.push(candidate);
        return;
    }
    let (worst, worst_cost) = list
        .iter()
        .enumerate()
        .map(|(index, path)| (index, path.cost))
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .unwrap_or((0, f32::MAX));
    if candidate.cost < worst_cost {
        list[worst] = candidate;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIMP: &str = "# Rime dictionary\n---\nname: test\n...\n\n你\tni\t973526\n好\thao\t378543\n号\thao\t120000\n你好\tni hao\t20728\n世界\tshi jie\t30808\n是\tshi\t900000\n界\tjie\t20000\n西\txi\t80000\n安\tan\t90000\n先\txian\t85126\n西安\txi an\t7816\n绿\tlv\t4675\n略\tlue\t2038\n";

    fn dictionary() -> Dictionary {
        Dictionary::from_bytes(&compile_simplified(SIMP).unwrap()).unwrap()
    }

    #[test]
    fn converts_words_and_sentences() {
        let d = dictionary();
        assert_eq!(d.convert("nihao"), "你好");
        assert_eq!(d.convert("nihaoshijie"), "你好世界");
        assert_eq!(d.convert("ni hao shi jie"), "你好世界");
    }

    #[test]
    fn apostrophes_and_spaces_split_syllables() {
        let d = dictionary();
        assert_eq!(d.convert("xian"), "先");
        assert_eq!(d.convert("xi'an"), "西安");
        assert_eq!(d.convert("xi an"), "西安");
    }

    #[test]
    fn umlaut_spellings() {
        let d = dictionary();
        assert_eq!(d.convert("lv"), "绿");
        assert_eq!(d.convert("lve"), "略");
        assert_eq!(d.convert("lüe"), "略");
    }

    #[test]
    fn unknown_letters_stay() {
        let d = dictionary();
        assert_eq!(d.convert("nihaoq"), "你好q");
    }

    #[test]
    fn several_candidates() {
        let d = dictionary();
        let list = d.candidates("hao", 5);
        assert_eq!(list[0], "好");
        assert!(list.contains(&"号".to_string()));
    }

    #[test]
    fn traditional_words_from_the_essay() {
        let luna = "---\nname: t\n...\n你\tni\n好\thao\t90%\n好\thao4\t10%\n世\tshi\n界\tjie\n";
        let essay = "你\t970000\n好\t378000\n世界\t84532\n你好\t21493\n";
        let d = Dictionary::from_bytes(&compile_traditional(luna, essay).unwrap()).unwrap();
        assert_eq!(d.convert("nihaoshijie"), "你好世界");
    }

    #[test]
    fn rejects_damaged_tables() {
        assert!(Dictionary::from_bytes(b"nonsense").is_err());
        let mut bytes = compile_simplified(SIMP).unwrap();
        bytes.truncate(bytes.len() - 3);
        assert!(Dictionary::from_bytes(&bytes).is_err());
    }
}
