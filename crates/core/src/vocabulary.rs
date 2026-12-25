//! The user's list of names and terms (`transcription.vocabulary`). Parakeet is steered towards them while
//! decoding; every model's text takes their spelling afterwards ("nextcloud" -> "Nextcloud"), also for names that only
//! sound like them ("Kaschinski" -> "Kaszynski").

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

/// The list with one more term. The same word in other letters gives way to it; a full list stays as it is.
pub fn with(list: &[String], term: &str) -> Vec<String> {
    let mut list: Vec<String> = list.iter().filter(|t| t.to_lowercase() != term.to_lowercase()).cloned().collect();
    list.push(term.to_string());
    terms(&list)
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

/// Writes each listed term the way the list does, wherever the text has it in other letter case or, for names, spelled
/// by ear. Never changes the number of words.
pub fn respell(text: &str, terms: &[String]) -> String {
    terms.iter().fold(by_ear(text, terms), |text, term| {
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

/// Replaces capitalised words that are not on the list but sound like exactly one word that is. With 200 common names on
/// the list this touched 17 of 157,000 words of correct text (Dec 2026).
fn by_ear(text: &str, terms: &[String]) -> String {
    let mut listed: Vec<(&str, String, Vec<char>)> = terms.iter().flat_map(|t| words(t)).map(|w| (w, w.to_lowercase(), sound(w))).filter(|(.., s)| s.len() >= 4).collect();
    listed.sort_by(|a, b| a.1.cmp(&b.1));
    listed.dedup_by(|a, b| a.1 == b.1);
    if listed.is_empty() {
        return text.to_string();
    }
    let mut out = String::with_capacity(text.len());
    let mut copied = 0;
    for word in words(text).filter(|w| w.starts_with(char::is_uppercase)) {
        let (lower, heard) = (word.to_lowercase(), sound(word));
        // "Alexanders" is no misheard "Alexander".
        let mut close = listed.iter().filter(|(_, listed, _)| !listed.starts_with(&lower) && !lower.starts_with(listed.as_str())).filter(|(.., s)| {
            let slack = s.len() / 7;
            s.len().abs_diff(heard.len()) <= slack && distance(s, &heard) <= slack
        });
        if let (Some((right, ..)), None, false) = (close.next(), close.next(), listed.iter().any(|(_, listed, _)| *listed == lower)) {
            let at = word.as_ptr() as usize - text.as_ptr() as usize;
            out.push_str(&text[copied..at]);
            out.push_str(right);
            copied = at + word.len();
        }
    }
    out.push_str(&text[copied..]);
    out
}

fn words(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| !c.is_alphabetic()).filter(|w| !w.is_empty())
}

/// Roughly how a name sounds, the same for spellings that sound alike in the languages people mix here: "Meier" and
/// "Mayr", "Schmidt" and "Schmitt", "Kaschinski" and "Kaszynski".
fn sound(word: &str) -> Vec<char> {
    // In this order: longer groups of letters before what they are made of.
    const ALIKE: [(&str, &str); 36] = [
        ("ß", "ss"), ("ä", "e"), ("ae", "e"), ("oe", "ö"), ("ue", "ü"), ("tsch", "s"), ("sch", "s"), ("chs", "ks"), ("ck", "k"), ("cz", "s"),
        ("sz", "s"), ("sh", "s"), ("ch", "s"), ("tz", "s"), ("ts", "s"), ("ph", "f"), ("th", "t"), ("dt", "t"), ("qu", "kv"), ("x", "ks"), ("ce", "se"),
        ("ci", "si"), ("cy", "si"), ("c", "k"), ("z", "s"), ("w", "v"), ("ey", "ai"),
        ("ei", "ai"), ("ay", "ai"), ("eu", "oi"), ("oy", "oi"), ("ie", "i"), ("y", "i"), ("j", "i"), ("ou", "u"), ("oo", "u"),
    ];
    let word = ALIKE.iter().fold(word.to_lowercase(), |word, (from, to)| word.replace(from, to));
    let plain = |c| match c {
        'á' | 'à' | 'â' | 'ã' | 'å' | 'ą' => 'a',
        'é' | 'è' | 'ê' | 'ë' | 'ę' | 'ě' => 'e',
        'í' | 'ì' | 'î' | 'ï' | 'ý' | 'ı' => 'i',
        'ó' | 'ò' | 'ô' | 'õ' => 'o',
        'ø' | 'ő' => 'ö',
        'ú' | 'ù' | 'û' | 'ů' => 'u',
        'ű' => 'ü',
        'ç' | 'č' | 'ć' | 'š' | 'ś' | 'ş' | 'ș' | 'ž' | 'ż' | 'ź' => 's',
        'ñ' | 'ń' | 'ň' => 'n',
        'ł' => 'l',
        'ř' => 'r',
        c => c,
    };
    let letters: Vec<char> = word.chars().map(plain).collect();
    let vowel = |c: Option<&char>| c.is_some_and(|c| "aeiouöü".contains(*c));
    let mut out = Vec::new();
    for (i, &c) in letters.iter().enumerate() {
        let (before, after) = (i.checked_sub(1).map(|i| &letters[i]), letters.get(i + 1));
        let hard = !vowel(after) && !after.is_some_and(|c| "lrmnbdg".contains(*c));
        let c = match c {
            // Heard only as a longer vowel: "Brahms".
            'h' if vowel(before) && !vowel(after) => continue,
            'd' if hard => 't',
            'b' if hard => 'p',
            'g' if hard => 'k',
            c => c,
        };
        if out.last() != Some(&c) {
            out.push(c);
        }
    }
    out
}

/// How many letters to change, add or leave out to get from `a` to `b`.
fn distance(a: &[char], b: &[char]) -> usize {
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.iter().enumerate() {
        let mut left = i + 1;
        for (j, y) in b.iter().enumerate() {
            let here = (row[j] + usize::from(x != y)).min(row[j + 1] + 1).min(left + 1);
            row[j] = std::mem::replace(&mut left, here);
        }
        row[b.len()] = left;
    }
    row[b.len()]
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
    fn names_heard_by_ear_take_the_listed_spelling() {
        let fix = |heard: &str, listed: &str| respell(heard, &s(&[listed]));
        for (heard, right) in [("Zintara", "Zyntara"), ("Bolwegs", "Bolvex"), ("Kashinchi", "Kaszynski"), ("Kaschinski", "Kaszynski"), ("Meier", "Mayr"), ("Schmitt", "Schmidt"), ("Jannik", "Yannick"), ("Filip", "Philipp"), ("Katrin", "Kathrin"), ("Olambra", "Holambra")] {
            assert_eq!(fix(heard, right), right);
        }
        assert_eq!(fix("Gestern rief Kashinchi an, Herr Weber nicht.", "Anna Kaszynski"), "Gestern rief Kaszynski an, Herr Weber nicht.");
        assert_eq!(fix("Das Zintara-Projekt läuft.", "Zyntara"), "Das Zyntara-Projekt läuft.");
        // Another word, a form of the name, no name at all, a second person who is called that.
        for (text, listed) in [("Vögel", "Vogel"), ("Alexanders", "Alexander"), ("Finder", "Winter"), ("die feier war schön", "Feyer"), ("Müller", "Miller")] {
            assert_eq!(fix(text, listed), text);
        }
        assert_eq!(respell("Maier und Meyer", &s(&["Meyer", "Mayr"])), "Maier und Meyer");
        assert_eq!((distance(&['a', 'b', 'c'], &['a', 'c']), distance(&['a'], &['b', 'a', 'b']), distance(&[], &['a'])), (1, 2, 1));
    }

    #[test]
    fn tokenizes_greedily_into_known_pieces() {
        let tokens: HashSet<String> = ["▁Ka", "▁K", "ti", "o", "▁Nof", "or", "get", "t", "i"].iter().map(|t| t.to_string()).collect();
        assert_eq!(tokenize(&s(&["Katio", "Noforgetti", "Zebra"]), &tokens), s(&["▁Ka ti o", "▁Nof or get ti"]));
    }
}
