//! The sounds of Persian in IPA, between slashes: «/kæduje/».

use regex::Regex;
use std::sync::LazyLock;
use unicode_normalization::UnicodeNormalization;

/// Each sound of Persian and how a voice of Pokka says it. Pokka has phoneme tokens for English and French only; measured on Persian
/// words, this mix comes closest: the French «e» and «o», the rest from English, and Persian letters for what neither has.
/// Two letters come before one, so that the longest is read first.
const SOUNDS: [(&str, &str); 29] = [
    ("tʃ", "<en:ʧ>"),
    ("dʒ", "<en:ʤ>"),
    ("æ", "<en:æ>"),
    ("e", "<fr:e>"),
    ("o", "<fr:o>"),
    ("ɒ", "<en:ɑ><en:ː>"),
    ("i", "<en:i><en:ː>"),
    ("u", "<en:u><en:ː>"),
    ("p", "<en:p>"),
    ("b", "<en:b>"),
    ("t", "<en:t>"),
    ("d", "<en:d>"),
    ("k", "<en:k>"),
    ("ɡ", "<en:ɡ>"),
    ("ɢ", "ق"),
    ("ʔ", "<en:ʔ>"),
    ("f", "<en:f>"),
    ("v", "<en:v>"),
    ("s", "<en:s>"),
    ("z", "<en:z>"),
    ("ʃ", "<en:ʃ>"),
    ("ʒ", "<en:ʒ>"),
    ("x", "خ"),
    ("h", "<en:h>"),
    ("m", "<en:m>"),
    ("n", "<en:n>"),
    ("l", "<en:l>"),
    ("r", "<en:ɹ>"),
    ("j", "<en:j>"),
];

/// Other ways to write the same sounds: with a length mark, or as other sources and keyboards write them.
fn usual(c: char) -> Option<&'static str> {
    Some(match c {
        'ː' | 'ˈ' | '.' | '\u{361}' => "",
        'a' => "æ",
        'ɑ' | 'â' => "ɒ",
        'ɛ' => "e",
        'ɔ' => "o",
        'ʧ' => "tʃ",
        'ʤ' => "dʒ",
        'g' => "ɡ",
        'q' | 'ɣ' | 'ʁ' => "ɢ",
        'ɾ' | 'ɹ' => "r",
        'χ' => "x",
        _ => return None,
    })
}

/// The sounds of a word in IPA, or nothing when some of it is not a sound of Persian.
pub fn read_ipa(ipa: &str) -> Option<Vec<&'static str>> {
    let mut tidy = String::new();
    for c in ipa.nfc() {
        match usual(c) {
            Some(sound) => tidy.push_str(sound),
            None => tidy.push(c),
        }
    }
    let mut rest = tidy.as_str();
    let mut sounds = Vec::new();
    while !rest.is_empty() {
        let (sound, _) = SOUNDS.iter().find(|(sound, _)| rest.starts_with(sound))?;
        sounds.push(*sound);
        rest = &rest[sound.len()..];
    }
    (!sounds.is_empty()).then_some(sounds)
}

/// The text for Pokka: words in IPA become its phoneme tokens. What is not Persian IPA stays as it is written.
pub fn for_pokka(text: &str) -> String {
    static BETWEEN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"/([^/\s]+)/").unwrap());
    BETWEEN
        .replace_all(text, |found: &regex::Captures| match read_ipa(&found[1]) {
            Some(sounds) => {
                sounds.iter().map(|sound| SOUNDS.iter().find(|(s, _)| s == sound).map_or("", |(_, token)| token)).collect()
            }
            None => found[0].to_string(),
        })
        .into_owned()
}
