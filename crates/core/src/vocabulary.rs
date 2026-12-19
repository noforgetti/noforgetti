//! The user's list of names and terms (`transcription.vocabulary`). Parakeet is steered towards them while
//! decoding; every model's text takes their spelling afterwards ("nextcloud" -> "Nextcloud").

use std::collections::HashSet;

/// Beyond this, steering slows decoding down.
pub const MAX_TERMS: usize = 200;

/// How strongly Parakeet prefers a listed term. 3 corrected names that 2 still missed, and inserted
/// nothing in a recording without them (Dec 2026).
pub const BOOST: f32 = 3.0;

/// The usable terms: characters that would break a note or the hotword file removed, 2 to 60 characters,
/// no duplicates in any letter case.
pub fn terms(raw: &[String]) -> Vec<String> {
    let mut seen = HashSet::new();
    raw.iter()
        .map(|t| clean(t))
        .filter(|t| (2..=60).contains(&t.chars().count()))
        .filter(|t| seen.insert(t.to_lowercase()))
        .take(MAX_TERMS)
        .collect()
}

/// Splits what the user typed (one per line, or separated by commas or semicolons) into terms.
pub fn parse(text: &str) -> Vec<String> {
    terms(&text.split(['\n', '\r', ',', ';']).map(String::from).collect::<Vec<_>>())
}

fn clean(term: &str) -> String {
    let spaced: String = term.chars().map(|c| if c.is_whitespace() || ":*#|[]".contains(c) { ' ' } else { c }).collect();
    spaced.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The terms as model tokens, one term per line, for sherpa-onnx's hotword file. Parakeet ships no
/// tokenizer, so each word is split greedily into the longest pieces its token list has; any split that
/// spells the word steers the decoder to it. Terms the tokens cannot spell are left out.
pub fn tokenize(terms: &[String], tokens: &HashSet<String>) -> Vec<String> {
    terms.iter().filter_map(|term| pieces(term, tokens)).collect()
}

fn pieces(term: &str, tokens: &HashSet<String>) -> Option<String> {
    let mut out = Vec::new();
    for word in term.split_whitespace() {
        // SentencePiece marks the start of a word with ▁.
        let mut rest = format!("▁{word}");
        while !rest.is_empty() {
            let cut = rest.char_indices().map(|(i, _)| i).chain([rest.len()]).rev().find(|&i| i > 0 && tokens.contains(&rest[..i]))?;
            out.push(rest[..cut].to_string());
            rest = rest[cut..].to_string();
        }
    }
    Some(out.join(" "))
}

/// Writes each listed term the way the list does wherever the text has it in other letter case.
pub fn respell(text: &str, terms: &[String]) -> String {
    terms.iter().fold(text.to_string(), |text, term| {
        let chars: Vec<char> = text.chars().collect();
        let mut out = String::with_capacity(text.len());
        let mut i = 0;
        while i < chars.len() {
            match word_at(&chars, i, term) {
                Some(n) => {
                    out.push_str(term);
                    i += n;
                }
                None => {
                    out.push(chars[i]);
                    i += 1;
                }
            }
        }
        out
    })
}

/// Whether `text` has `word` as a whole word, in any letter case.
pub fn has_word(text: &str, word: &str) -> bool {
    let chars: Vec<char> = text.chars().collect();
    (0..chars.len()).any(|i| word_at(&chars, i, word).is_some())
}

/// How many characters of `chars` from `i` spell `word` (in any case) as a whole word, if they do.
fn word_at(chars: &[char], i: usize, word: &str) -> Option<usize> {
    let letter = |c: char| c.is_alphanumeric();
    if word.is_empty() || (i > 0 && letter(chars[i - 1])) {
        return None;
    }
    let want: Vec<char> = word.chars().flat_map(char::to_lowercase).collect();
    let (mut matched, mut n) = (0, 0);
    while matched < want.len() {
        for c in chars.get(i + n)?.to_lowercase() {
            if want.get(matched) != Some(&c) {
                return None;
            }
            matched += 1;
        }
        n += 1;
    }
    (chars.get(i + n).is_none_or(|&c| !letter(c))).then_some(n)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|t| t.to_string()).collect()
    }

    #[test]
    fn terms_are_cleaned_and_deduplicated() {
        assert_eq!(terms(&s(&["  Nextcloud ", "nextcloud", "a", "Kanzlei  Müller", "[[Wiki]]", "x:y"])), s(&["Nextcloud", "Kanzlei Müller", "Wiki", "x y"]));
        assert_eq!(parse("Katio, Noforgetti\nSherpa;  \n"), s(&["Katio", "Noforgetti", "Sherpa"]));
        assert_eq!(terms(&vec!["ab".to_string(); 3]).len(), 1);
    }

    #[test]
    fn respells_whole_words_only() {
        let terms = s(&["Nextcloud", "Müller", "IT"]);
        assert_eq!(respell("wir nutzen nextcloud, sagt MÜLLER.", &terms), "wir nutzen Nextcloud, sagt Müller.");
        // Inside another word nothing changes.
        assert_eq!(respell("nextcloudserver und mitarbeiter", &terms), "nextcloudserver und mitarbeiter");
        assert_eq!(respell("die it ist da", &terms), "die IT ist da");
        assert!(has_word("Hallo, hier ist Mia.", "mia"));
        assert!(!has_word("Hallo Miami", "Mia"));
    }

    #[test]
    fn tokenizes_greedily_into_known_pieces() {
        let tokens: HashSet<String> = ["▁Ka", "▁K", "ti", "o", "▁Nof", "or", "get", "t", "i"].iter().map(|t| t.to_string()).collect();
        assert_eq!(tokenize(&s(&["Katio", "Noforgetti", "Zebra"]), &tokens), s(&["▁Ka ti o", "▁Nof or get ti"]));
    }
}
