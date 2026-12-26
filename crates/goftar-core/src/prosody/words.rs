//! What words tell about how a sentence is said. A few lists instead of a parser: they are easy to correct, and a miss only leaves the
//! reading of the model as it is.

use crate::{Language, Mood};
use regex::Regex;
use std::sync::LazyLock;

fn one_of(list: &str, word: &str) -> bool {
    list.split('|').any(|known| known == word)
}
fn listed(fa: &str, en: &str, word: &str, language: Language) -> bool {
    match language {
        Language::Fa => one_of(fa, word),
        Language::En => one_of(en, &word.to_lowercase()),
    }
}

/// Listeners wait for what comes after these, so the teller stops before them.
pub fn is_turn(word: &str, language: Language) -> bool {
    listed("ناگهان|یهو|یهویی|یکهو|یک‌دفعه|یه‌دفعه|یکدفعه|یه‌هو", "suddenly", word, language)
}
/// Calls that are nearly sung.
pub fn is_call(word: &str, language: Language) -> bool {
    listed("وای|آخ|آه|اوه|واو|هورا|آهان|اوف", "wow|oh|ah|aha|hooray|ouch|hey", word, language)
}
/// Words that say how much; a happy or an excited voice leans on them.
pub fn is_measure(word: &str, language: Language) -> bool {
    listed("خیلی|چقدر|چه‌قدر|همه‌ی|همه|اصلا|اصلاً|هیچ", "very|so|all|never|really", word, language)
}
pub fn is_number(word: &str, language: Language) -> bool {
    listed(
        "یک|یه|دو|سه|چهار|پنج|شش|شیش|هفت|هشت|نه|ده|یازده|دوازده|سیزده|چهارده|پانزده|پونزده|شانزده|شونزده|هفده|هیفده|هجده|هیجده|نوزده|بیست",
        "one|two|three|four|five|six|seven|eight|nine|ten|eleven|twelve",
        word,
        language,
    )
}
/// A new thought starts with these wherever they are,
pub fn opens(word: &str, language: Language) -> bool {
    listed("ولی|اما|چون|وقتی|اگه|اگر|پس|بعدش|انگار|درحالی‌که", "but|because|although|while|unless", word, language)
}
/// and with these only after a verb.
pub fn opens_after_verb(word: &str) -> bool {
    one_of("تا|بعد", word)
}

/// Whether a Persian word is a verb.
pub fn is_verb(word: &str) -> bool {
    static VERB: LazyLock<Regex> = LazyLock::new(|| {
        const STEMS: &str = "کرد|شد|بود|گفت|رفت|زد|داد|گرفت|کشید|آورد|گذاشت|رسید|نشست|برداشت|داشت|اومد|آمد|افتاد|پرید|دوید|دید|خورد|بست|موند|ماند|خندید|شنید|ترسید|خوابید|ایستاد|کنید|کن|شو|شمرد|چرخید|برگشت|باش|هست|نیست|مونده|شده|کرده|بوده|رفته";
        Regex::new(&format!(
            "^(?:ن?می[\u{200c} ]?\\p{{L}}+|(?:در|بر|ن|ب)?(?:{STEMS})(?:م|ی|ه|یم|ید|ین|ن|ند)?|ب\\p{{L}}{{2,}}(?:ین|یم|ید|ن|م|ه))$"
        ))
        .unwrap()
    });
    VERB.is_match(word)
}

/// How much longer or shorter the rests are in a mood.
pub fn rest_of(mood: Mood) -> f64 {
    match mood {
        Mood::Neutral => 1.0,
        Mood::Happy => 0.9,
        Mood::Excited | Mood::Angry => 0.8,
        Mood::Afraid => 1.1,
        Mood::Sad | Mood::Soft => 1.25,
    }
}
