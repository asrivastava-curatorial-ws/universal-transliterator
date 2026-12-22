//! Romaji to hiragana with Mozc's romaji table (`romanji-hiragana.tsv`, BSD-3-Clause),
//! read longest match first, plus the rule IMEs use for a doubled n before a vowel
//! (`konnichiha` → こんにちは, `onna` → おんな).

use std::collections::HashMap;
use std::sync::OnceLock;

/// Mozc's table: romaji, kana, and the letters carried on (`kk` → っ, carrying `k`).
const TABLE: &str = include_str!("romanji-hiragana.tsv");

struct Rules {
    map: HashMap<&'static str, (&'static str, &'static str)>,
    longest: usize,
}

fn rules() -> &'static Rules {
    static RULES: OnceLock<Rules> = OnceLock::new();
    RULES.get_or_init(|| {
        let mut map = HashMap::new();
        let mut longest = 1;
        for line in TABLE.lines() {
            let mut fields = line.split('\t');
            let (Some(input), Some(output)) = (fields.next(), fields.next()) else {
                continue;
            };
            if input.is_empty() {
                continue;
            }
            let pending = fields.next().unwrap_or("");
            longest = longest.max(input.chars().count());
            map.insert(input, (output, pending));
        }
        Rules { map, longest }
    })
}

fn is_vowel(ch: char) -> bool {
    matches!(ch, 'a' | 'i' | 'u' | 'e' | 'o')
}

/// Romaji (any case) as hiragana. Letters that spell nothing are kept as typed.
pub fn romaji_to_hiragana(input: &str) -> String {
    let rules = rules();
    let mut rest: Vec<char> = input.to_lowercase().chars().collect();
    let mut output = String::with_capacity(input.len() * 3);
    let mut index = 0;
    while index < rest.len() {
        // "nn" before a vowel: ん, and the second n starts the next syllable.
        if rest[index] == 'n'
            && rest.get(index + 1) == Some(&'n')
            && rest.get(index + 2).is_some_and(|ch| is_vowel(*ch))
        {
            output.push('ん');
            index += 1;
            continue;
        }
        let mut matched = None;
        for length in (1..=rules.longest.min(rest.len() - index)).rev() {
            let key: String = rest[index..index + length].iter().collect();
            if let Some(&(kana, pending)) = rules.map.get(key.as_str()) {
                matched = Some((length, kana, pending));
                break;
            }
        }
        match matched {
            Some((length, kana, pending)) => {
                output.push_str(kana);
                if pending.is_empty() {
                    index += length;
                } else {
                    // Replace the matched letters with the ones carried on.
                    let carried: Vec<char> = pending.chars().collect();
                    let tail = rest.split_off(index + length);
                    rest.truncate(index);
                    rest.extend(carried);
                    rest.extend(tail);
                }
            }
            None => {
                output.push(rest[index]);
                index += 1;
            }
        }
    }
    output
}

/// Hiragana as katakana; everything else unchanged.
pub fn hiragana_to_katakana(text: &str) -> String {
    text.chars()
        .map(|ch| match ch {
            '\u{3041}'..='\u{3096}' | '\u{309D}' | '\u{309E}' => {
                char::from_u32(ch as u32 + 0x60).unwrap_or(ch)
            }
            _ => ch,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn common_words() {
        assert_eq!(romaji_to_hiragana("watashiha"), "わたしは");
        assert_eq!(romaji_to_hiragana("konnichiha"), "こんにちは");
        assert_eq!(romaji_to_hiragana("konnnichiha"), "こんにちは");
        assert_eq!(romaji_to_hiragana("onna"), "おんな");
        assert_eq!(romaji_to_hiragana("kin'en"), "きんえん");
        assert_eq!(romaji_to_hiragana("shinbun"), "しんぶん");
        assert_eq!(romaji_to_hiragana("gakkou"), "がっこう");
        assert_eq!(romaji_to_hiragana("matcha"), "まっちゃ");
        assert_eq!(romaji_to_hiragana("ra-men"), "らーめん");
        assert_eq!(romaji_to_hiragana("Tokyo"), "ときょ");
        assert_eq!(romaji_to_hiragana("toukyou"), "とうきょう");
        assert_eq!(romaji_to_hiragana("hon'ya"), "ほんや");
        assert_eq!(romaji_to_hiragana("takusan'nohito"), "たくさんのひと");
    }

    #[test]
    fn katakana() {
        assert_eq!(hiragana_to_katakana("らーめん"), "ラーメン");
        assert_eq!(hiragana_to_katakana("ゔぁ"), "ヴァ");
    }
}
