//! Japanese input, offline: romaji to kana with Mozc's romaji table, and kana to
//! kanji with Mozc's open-source dictionary.
//!
//! [`romaji_to_hiragana`] follows the usual IME rules (`kk` → っ, `n'`/`nn` → ん,
//! `konnichiha` → こんにちは). [`compile`] turns Mozc's dictionary files (downloaded
//! once by the app) into a compact table; [`Dictionary::convert`] finds the cheapest
//! reading of a kana phrase as words, using each word's cost and the cost of each
//! part of speech following another (Mozc's connection matrix), the way Mozc and
//! MeCab segment text. [`Dictionary::alternatives`] offers other spellings of each
//! segment for the alternatives bar.

use std::collections::HashMap;

mod romaji;
pub use romaji::{hiragana_to_katakana, romaji_to_hiragana};

const MAGIC: &[u8; 4] = b"UTJA";
const FORMAT: u8 = 1;
/// The longest reading, in characters, looked up.
const MAX_READING: usize = 24;
/// Cost of a kana that no word explains (kept as typed).
const UNKNOWN_COST: i32 = 12_000;
/// Base cost of an unknown katakana word (a run with "ー"), plus this much per character.
const KATAKANA_COST: i32 = 2_000;
const KATAKANA_PER_CHAR: i32 = 1_500;
/// The longest loanword, in kana, offered in katakana.
const MAX_LOANWORD: usize = 16;

/// The entries of Mozc's dictionary files and its connection matrix, compiled.
pub struct Dictionary {
    bytes: Vec<u8>,
    size: usize,
    noun: u16,
    readings: usize,
    entries_at: usize,
    connection_at: usize,
    arena_at: usize,
    reading_count: usize,
}

#[derive(Clone, Copy, Debug)]
struct Word {
    lid: u16,
    rid: u16,
    cost: i32,
    surface: (u32, u16),
}

/// A word placed in the lattice.
#[derive(Clone, Debug)]
struct Node {
    start: usize,
    end: usize,
    lid: u16,
    rid: u16,
    cost: i32,
    surface: String,
    best: i32,
    previous: Option<usize>,
}

/// One segment of a conversion: the kana it reads and the text chosen for it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Segment {
    pub reading: String,
    pub text: String,
}

/// One dictionary word while compiling: left id, right id, cost and surface.
type RawWord = (u16, u16, i16, String);

/// Compiles Mozc's `dictionary00.txt`…`dictionary09.txt` (concatenated or one by one)
/// and `connection_single_column.txt` into the table [`Dictionary::from_bytes`] reads.
/// `id_def` is Mozc's `id.def`, used to find the id of a general noun.
pub fn compile(dictionaries: &[&str], connection: &str, id_def: &str) -> Result<Vec<u8>, String> {
    let noun = id_def
        .lines()
        .find_map(|line| {
            let (id, name) = line.split_once(' ')?;
            (name.trim() == "名詞,一般,*,*,*,*,*")
                .then(|| id.parse::<u16>().ok())
                .flatten()
        })
        .ok_or("Mozc's id.def has no general noun.")?;
    let mut lines = connection.lines();
    let size: usize = lines
        .next()
        .and_then(|line| line.trim().parse().ok())
        .filter(|size| (1..=8192).contains(size))
        .ok_or("Mozc's connection matrix has no size line.")?;
    let mut matrix: Vec<i16> = Vec::with_capacity(size * size);
    for line in lines {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let value: i32 = line
            .parse()
            .map_err(|_| "Mozc's connection matrix has a bad number.")?;
        matrix.push(value.clamp(i16::MIN as i32, i16::MAX as i32) as i16);
    }
    if matrix.len() != size * size {
        return Err(format!(
            "Mozc's connection matrix has {} costs, not {}.",
            matrix.len(),
            size * size
        ));
    }
    // reading → words
    let mut by_reading: HashMap<String, Vec<RawWord>> = HashMap::new();
    for text in dictionaries {
        for line in text.lines() {
            let mut fields = line.split('\t');
            let (Some(reading), Some(lid), Some(rid), Some(cost), Some(surface)) = (
                fields.next(),
                fields.next(),
                fields.next(),
                fields.next(),
                fields.next(),
            ) else {
                continue;
            };
            let (Ok(lid), Ok(rid), Ok(cost)) =
                (lid.parse::<u16>(), rid.parse::<u16>(), cost.parse::<i32>())
            else {
                continue;
            };
            if reading.is_empty()
                || surface.is_empty()
                || lid as usize >= size
                || rid as usize >= size
            {
                continue;
            }
            let cost = cost.clamp(i16::MIN as i32, i16::MAX as i32) as i16;
            by_reading.entry(reading.to_string()).or_default().push((
                lid,
                rid,
                cost,
                surface.to_string(),
            ));
        }
    }
    if by_reading.is_empty() {
        return Err("Mozc's dictionary files have no words.".into());
    }
    let mut readings: Vec<(String, Vec<RawWord>)> = by_reading.into_iter().collect();
    readings.sort_by(|a, b| a.0.as_bytes().cmp(b.0.as_bytes()));
    let mut arena = String::new();
    let mut interned: HashMap<String, (u32, u16)> = HashMap::new();
    let mut intern = |value: &str, arena: &mut String| -> (u32, u16) {
        if let Some(&slot) = interned.get(value) {
            return slot;
        }
        let slot = (
            arena.len() as u32,
            value.len().min(u16::MAX as usize) as u16,
        );
        arena.push_str(value);
        interned.insert(value.to_string(), slot);
        slot
    };
    let mut reading_table: Vec<u8> = Vec::with_capacity(readings.len() * 12);
    let mut entry_table: Vec<u8> = Vec::new();
    let mut entry_count: u32 = 0;
    for (reading, mut words) in readings {
        words.sort_by_key(|word| word.2);
        // The same spelling with the same part of speech twice: keep the cheaper one.
        words.dedup_by(|a, b| a.0 == b.0 && a.1 == b.1 && a.3 == b.3);
        let reading_slot = intern(&reading, &mut arena);
        reading_table.extend_from_slice(&reading_slot.0.to_le_bytes());
        reading_table.extend_from_slice(&reading_slot.1.to_le_bytes());
        reading_table.extend_from_slice(&entry_count.to_le_bytes());
        reading_table.extend_from_slice(&(words.len().min(u16::MAX as usize) as u16).to_le_bytes());
        for (lid, rid, cost, surface) in words.into_iter().take(u16::MAX as usize) {
            let slot = intern(&surface, &mut arena);
            entry_table.extend_from_slice(&lid.to_le_bytes());
            entry_table.extend_from_slice(&rid.to_le_bytes());
            entry_table.extend_from_slice(&cost.to_le_bytes());
            entry_table.extend_from_slice(&slot.0.to_le_bytes());
            entry_table.extend_from_slice(&slot.1.to_le_bytes());
            entry_count += 1;
        }
    }
    let reading_count = (reading_table.len() / 12) as u32;
    let mut out = Vec::with_capacity(
        32 + reading_table.len() + entry_table.len() + matrix.len() * 2 + arena.len(),
    );
    out.extend_from_slice(MAGIC);
    out.push(FORMAT);
    out.extend_from_slice(&(size as u16).to_le_bytes());
    out.extend_from_slice(&noun.to_le_bytes());
    out.extend_from_slice(&reading_count.to_le_bytes());
    out.extend_from_slice(&entry_count.to_le_bytes());
    out.extend_from_slice(&(arena.len() as u32).to_le_bytes());
    out.extend_from_slice(&reading_table);
    out.extend_from_slice(&entry_table);
    for value in &matrix {
        out.extend_from_slice(&value.to_le_bytes());
    }
    out.extend_from_slice(arena.as_bytes());
    Ok(out)
}

const HEADER: usize = 4 + 1 + 2 + 2 + 4 + 4 + 4;

impl Dictionary {
    /// Loads a table written by [`compile`].
    pub fn from_bytes(bytes: Vec<u8>) -> Result<Dictionary, String> {
        let damaged = || "The Japanese dictionary is damaged; install it again.".to_string();
        if bytes.len() < HEADER || &bytes[..4] != MAGIC {
            return Err(damaged());
        }
        if bytes[4] != FORMAT {
            return Err(
                "The Japanese dictionary is from another version; install it again.".into(),
            );
        }
        let u16_at = |at: usize| u16::from_le_bytes([bytes[at], bytes[at + 1]]);
        let u32_at = |at: usize| {
            u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]])
        };
        let size = u16_at(5) as usize;
        let noun = u16_at(7);
        let reading_count = u32_at(9) as usize;
        let entry_count = u32_at(13) as usize;
        let arena_len = u32_at(17) as usize;
        let readings = HEADER;
        let entries_at = readings + reading_count * 12;
        let connection_at = entries_at + entry_count * 12;
        let arena_at = connection_at + size * size * 2;
        if size == 0 || noun as usize >= size || bytes.len() != arena_at + arena_len {
            return Err(damaged());
        }
        std::str::from_utf8(&bytes[arena_at..]).map_err(|_| damaged())?;
        let dictionary = Dictionary {
            bytes,
            size,
            noun,
            readings,
            entries_at,
            connection_at,
            arena_at,
            reading_count,
        };
        // Spot-check that every reading points inside the tables.
        for index in (0..reading_count).step_by(997) {
            let (_, first, count) = dictionary.reading(index);
            if first + count > entry_count {
                return Err(damaged());
            }
        }
        Ok(dictionary)
    }

    fn u16_at(&self, at: usize) -> u16 {
        u16::from_le_bytes([self.bytes[at], self.bytes[at + 1]])
    }

    fn u32_at(&self, at: usize) -> u32 {
        u32::from_le_bytes([
            self.bytes[at],
            self.bytes[at + 1],
            self.bytes[at + 2],
            self.bytes[at + 3],
        ])
    }

    fn arena(&self, (start, len): (u32, u16)) -> &str {
        let from = self.arena_at + start as usize;
        let to = (from + len as usize).min(self.bytes.len());
        std::str::from_utf8(&self.bytes[from..to]).unwrap_or_default()
    }

    /// (reading text, first entry, entry count) of the `index`th reading.
    fn reading(&self, index: usize) -> ((u32, u16), usize, usize) {
        let at = self.readings + index * 12;
        (
            (self.u32_at(at), self.u16_at(at + 4)),
            self.u32_at(at + 6) as usize,
            self.u16_at(at + 10) as usize,
        )
    }

    fn word(&self, index: usize) -> Word {
        let at = self.entries_at + index * 12;
        Word {
            lid: self.u16_at(at),
            rid: self.u16_at(at + 2),
            cost: self.u16_at(at + 4) as i16 as i32,
            surface: (self.u32_at(at + 6), self.u16_at(at + 10)),
        }
    }

    /// Words read exactly `reading`, cheapest first.
    fn lookup(&self, reading: &str) -> Vec<Word> {
        let key = reading.as_bytes();
        let mut low = 0;
        let mut high = self.reading_count;
        while low < high {
            let middle = (low + high) / 2;
            let (text, _, _) = self.reading(middle);
            match self.arena(text).as_bytes().cmp(key) {
                std::cmp::Ordering::Less => low = middle + 1,
                std::cmp::Ordering::Greater => high = middle,
                std::cmp::Ordering::Equal => {
                    let (_, first, count) = self.reading(middle);
                    return (first..first + count)
                        .map(|index| self.word(index))
                        .collect();
                }
            }
        }
        Vec::new()
    }

    /// The cost of a word with left id `lid` following one with right id `rid`.
    fn connection(&self, rid: u16, lid: u16) -> i32 {
        let index = rid as usize * self.size + lid as usize;
        let at = self.connection_at + index * 2;
        self.u16_at(at) as i16 as i32
    }

    /// Readings in the table (for tests and diagnostics).
    pub fn len(&self) -> usize {
        self.reading_count
    }

    pub fn is_empty(&self) -> bool {
        self.reading_count == 0
    }

    /// The lattice of every word that reads part of `kana`, with the cheapest path found.
    fn lattice(&self, kana: &[char]) -> (Vec<Node>, Option<usize>) {
        let n = kana.len();
        let mut nodes: Vec<Node> = Vec::new();
        // Nodes ending at each position, so a node finds its predecessors.
        let mut ending: Vec<Vec<usize>> = vec![Vec::new(); n + 1];
        let mut starting: Vec<Vec<usize>> = vec![Vec::new(); n + 1];
        let mut reading = String::new();
        for start in 0..n {
            reading.clear();
            for end in start + 1..=(start + MAX_READING).min(n) {
                reading.push(kana[end - 1]);
                for word in self.lookup(&reading) {
                    starting[start].push(nodes.len());
                    nodes.push(Node {
                        start,
                        end,
                        lid: word.lid,
                        rid: word.rid,
                        cost: word.cost,
                        surface: self.arena(word.surface).to_string(),
                        best: i32::MAX,
                        previous: None,
                    });
                }
            }
            // A kana nothing explains stays as typed.
            starting[start].push(nodes.len());
            nodes.push(Node {
                start,
                end: start + 1,
                lid: self.noun,
                rid: self.noun,
                cost: UNKNOWN_COST,
                surface: kana[start].to_string(),
                best: i32::MAX,
                previous: None,
            });
            // A loanword: kana with a long-vowel mark, in katakana. Every length is
            // offered, so the words after it decide where it ends.
            if kana[start] != 'ー' {
                let run_end = (start..n).find(|&i| !is_kana(kana[i])).unwrap_or(n);
                for end in start + 2..=(start + MAX_LOANWORD).min(run_end) {
                    if !kana[start..end].contains(&'ー') {
                        continue;
                    }
                    let surface: String = kana[start..end].iter().collect();
                    starting[start].push(nodes.len());
                    nodes.push(Node {
                        start,
                        end,
                        lid: self.noun,
                        rid: self.noun,
                        cost: KATAKANA_COST + KATAKANA_PER_CHAR * (end - start) as i32,
                        surface: hiragana_to_katakana(&surface),
                        best: i32::MAX,
                        previous: None,
                    });
                }
            }
        }
        for position in 0..n {
            for &index in &starting[position] {
                let (lid, cost) = (nodes[index].lid, nodes[index].cost);
                let mut best = i32::MAX;
                let mut previous = None;
                if position == 0 {
                    best = self.connection(0, lid) + cost;
                } else {
                    for &before in &ending[position] {
                        let prior = nodes[before].best;
                        if prior == i32::MAX {
                            continue;
                        }
                        let total = prior + self.connection(nodes[before].rid, lid) + cost;
                        if total < best {
                            best = total;
                            previous = Some(before);
                        }
                    }
                }
                nodes[index].best = best;
                nodes[index].previous = previous;
                let end = nodes[index].end;
                ending[end].push(index);
            }
        }
        let mut last = None;
        let mut best = i32::MAX;
        for &index in &ending[n] {
            if nodes[index].best == i32::MAX {
                continue;
            }
            let total = nodes[index].best + self.connection(nodes[index].rid, 0);
            if total < best {
                best = total;
                last = Some(index);
            }
        }
        (nodes, last)
    }

    /// The cheapest segmentation of `kana` into words.
    pub fn segments(&self, kana: &str) -> Vec<Segment> {
        let chars: Vec<char> = kana.chars().collect();
        if chars.is_empty() {
            return Vec::new();
        }
        let (nodes, last) = self.lattice(&chars);
        let mut path = Vec::new();
        let mut cursor = last;
        while let Some(index) = cursor {
            path.push(index);
            cursor = nodes[index].previous;
        }
        path.reverse();
        path.into_iter()
            .map(|index| Segment {
                reading: chars[nodes[index].start..nodes[index].end].iter().collect(),
                text: nodes[index].surface.clone(),
            })
            .collect()
    }

    /// Kana converted to the most likely kanji and kana.
    pub fn convert(&self, kana: &str) -> String {
        self.segments(kana)
            .into_iter()
            .map(|segment| segment.text)
            .collect()
    }

    /// Other spellings of each segment of the best conversion, cheapest first, with the
    /// segment's hiragana and katakana: `(segments, alternatives per segment)`.
    pub fn alternatives(&self, kana: &str, per_segment: usize) -> (Vec<Segment>, Vec<Vec<String>>) {
        let segments = self.segments(kana);
        let mut lists = Vec::with_capacity(segments.len());
        for segment in &segments {
            let mut words = self.lookup(&segment.reading);
            words.sort_by_key(|word| word.cost);
            let mut list: Vec<String> = Vec::new();
            for word in words {
                let text = self.arena(word.surface);
                if text != segment.text && !list.iter().any(|seen| seen == text) {
                    list.push(text.to_string());
                }
                if list.len() >= per_segment {
                    break;
                }
            }
            for kana_form in [
                segment.reading.clone(),
                hiragana_to_katakana(&segment.reading),
            ] {
                if kana_form != segment.text && !list.contains(&kana_form) {
                    list.push(kana_form);
                }
            }
            lists.push(list);
        }
        (segments, lists)
    }
}

fn is_kana(ch: char) -> bool {
    matches!(ch, '\u{3041}'..='\u{3096}' | '\u{30A1}'..='\u{30FA}' | 'ー')
}

#[cfg(test)]
mod tests {
    use super::*;

    // A toy dictionary: ids 0 BOS/EOS, 1 noun, 2 particle, 3 verb ending.
    const IDS: &str = "0 BOS/EOS,*,*,*,*,*,*\n1 名詞,一般,*,*,*,*,*\n2 助詞,係助詞,*,*,*,*,は\n3 助動詞,*,*,*,特殊・デス,基本形,です\n";
    const WORDS: &str = "わたし\t1\t1\t3000\t私\nわたし\t1\t1\t5000\t渡し\nは\t2\t2\t1000\tは\nは\t1\t1\t6000\t葉\nがくせい\t1\t1\t3500\t学生\nがく\t1\t1\t4000\t額\nせい\t1\t1\t4000\t性\nです\t3\t3\t500\tです\n";

    fn matrix() -> String {
        // Particles and endings are cheap after nouns; noun after noun is expensive.
        let size = 4;
        let mut lines = vec![size.to_string()];
        for rid in 0..size {
            for lid in 0..size {
                let cost = match (rid, lid) {
                    (1, 2) | (1, 3) => 0,
                    (2, 1) => 100,
                    (1, 1) => 2000,
                    (0, 1) => 0,
                    (_, 0) => 0,
                    _ => 3000,
                };
                lines.push(cost.to_string());
            }
        }
        lines.join("\n")
    }

    fn dictionary() -> Dictionary {
        Dictionary::from_bytes(compile(&[WORDS], &matrix(), IDS).unwrap()).unwrap()
    }

    #[test]
    fn converts_a_sentence() {
        let d = dictionary();
        assert_eq!(d.convert("わたしはがくせいです"), "私は学生です");
    }

    #[test]
    fn unknown_kana_and_loanwords() {
        let d = dictionary();
        assert_eq!(d.convert("ぬ"), "ぬ");
        assert_eq!(d.convert("らーめん"), "ラーメン");
    }

    #[test]
    fn segment_alternatives() {
        let d = dictionary();
        let (segments, lists) = d.alternatives("わたしは", 5);
        assert_eq!(segments[0].text, "私");
        assert_eq!(lists[0], ["渡し", "わたし", "ワタシ"]);
    }

    #[test]
    fn rejects_damaged_tables() {
        assert!(Dictionary::from_bytes(b"UTJA".to_vec()).is_err());
        let mut bytes = compile(&[WORDS], &matrix(), IDS).unwrap();
        bytes.pop();
        assert!(Dictionary::from_bytes(bytes).is_err());
    }
}
